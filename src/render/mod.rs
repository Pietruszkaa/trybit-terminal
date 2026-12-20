//! Rendering: the window (this module), the shared painter, and the offscreen path.
//!
//! The pipeline, the atlas and the quad building live in `painter`; a window and an
//! offscreen target differ only in where the pixels go. See ADR 0005.

pub mod atlas;
pub mod offscreen;
pub mod painter;

use std::sync::Arc;

use winit::window::Window;

use crate::emulator::Colour;
use crate::font::Fonts;
use painter::Painter;

/// The device limits both paths ask for: the conservative downlevel set, but with
/// the adapter's own cap on a texture side. Downlevel caps it at 2048 px, which a
/// 300x100 cell grid (2700x2000 px) passes, so a fixed cap would fail a large frame
/// on either path.
pub(crate) fn device_limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
    wgpu::Limits {
        max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d,
        ..wgpu::Limits::downlevel_defaults()
    }
}

/// One frame's timing, in milliseconds.
pub struct Timing {
    /// Building the instances and submitting the command buffer.
    pub cpu_ms: f64,
    /// `queue.submit` plus `frame.present`, which waits for the display.
    pub present_ms: f64,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
    adapter_name: String,
    /// What the surface says it can do, for the log: a mode the desk does not offer falls
    /// back, and a fallback is worth knowing about.
    present_modes: Vec<wgpu::PresentMode>,
    /// `TRYBIT_CAPTURE=<path>` writes the first frame that has a shell to that PNG and
    /// clears this. It is how the window is looked at on a compositor whose window
    /// position cannot be read.
    capture: Option<std::path::PathBuf>,
    /// `TRYBIT_CAPTURE_AFTER`: how many frames to draw before the picture is taken, so a
    /// pane has time to print what is to be looked at.
    capture_after: u32,
    frames: u32,
    /// The size the last resize event asked for, which the next frame takes.
    pending: Option<(u32, u32)>,
}

impl Renderer {
    pub fn new(
        window: Arc<Window>,
        backends: wgpu::Backends,
        background: Colour,
        font_size: f32,
        fonts: &Fonts,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window.clone())
            .map_err(|err| format!("cannot create a surface: {err}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .map_err(|err| format!("no usable adapter: {err}"))?;
        let info = adapter.get_info();
        let limits = device_limits(&adapter);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("trybit"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            memory_hints: Default::default(),
            trace: wgpu::Trace::Off,
        }))
        .map_err(|err| format!("no usable device: {err}"))?;

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|format| format.is_srgb())
            .unwrap_or(caps.formats[0]);
        let present_modes = caps.present_modes.clone();
        let capture = std::env::var_os("TRYBIT_CAPTURE").map(std::path::PathBuf::from);
        let capture_after = std::env::var("TRYBIT_CAPTURE_AFTER")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            // Fifo, and not `AutoVsync`: that mode prefers `FifoRelaxed`, which presents
            // as fast as the program can draw. The compositor then shows one of those
            // sizes per refresh, so a window dragged by its edge plays back where the
            // pointer was a moment ago, and reads as lag. Fifo makes every present wait
            // for the desk's next refresh, so the size on the screen is the newest one
            // and there is never a queue of older ones behind it.
            present_mode: wgpu::PresentMode::Fifo,
            // One frame of queue rather than two.
            desired_maximum_frame_latency: 1,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        let painter = Painter::new(&device, &queue, format, background, font_size, fonts)?;

        Ok(Self {
            surface,
            device,
            queue,
            config,
            painter,
            adapter_name: format!("{} ({:?})", info.name, info.backend),
            present_modes,
            capture,
            capture_after,
            frames: 0,
            pending: None,
        })
    }

    /// The clear colour of the next frame, after a theme change.
    pub fn set_background(&mut self, background: Colour) {
        self.painter.set_background(background);
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    /// The present modes the surface offers, for the log.
    pub fn present_modes(&self) -> &[wgpu::PresentMode] {
        &self.present_modes
    }

    /// The device the shell must use, so both drawing paths share one queue.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn font_name(&self) -> &str {
        self.painter.font_name()
    }

    /// The font database the shell shares with the grid's atlas.
    pub fn font_database(&self) -> &fontdb::Database {
        self.painter.database()
    }

    /// The grid's primary face, its cut and where it came from.
    pub fn face(&self) -> &str {
        self.painter.face()
    }

    /// The grid's bold face, or `None` when the family has no bold cut.
    pub fn bold_face(&self) -> Option<&str> {
        self.painter.bold_face()
    }

    /// Rasterises another font and swaps the atlas in place. No surface, device or
    /// window is touched, so the change shows on the next frame. Returns the new
    /// cell size, which decides the grid.
    pub fn set_font(&mut self, font_size: f32, fonts: &Fonts) -> Result<(u32, u32), String> {
        self.painter
            .set_font(&self.device, &self.queue, font_size, fonts)
    }

    /// True when the atlas still has glyphs to rasterise: draw the frame, then draw
    /// another, instead of stalling this one.
    pub fn pending(&self) -> bool {
        self.painter.pending()
    }

    pub fn cell_size(&self) -> (u32, u32) {
        self.painter.cell_size()
    }

    /// The surface size the last frame was drawn at, in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Quads drawn in the last frame: one background plus one per printable glyph.
    pub fn last_quads(&self) -> u32 {
        self.painter.quads()
    }

    /// Takes the new size, but leaves the surface alone: a drag sends many sizes before
    /// one frame is drawn, and each configure throws the frames in flight away. The frame
    /// that draws takes the last of them.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.pending = Some((width, height));
    }

    /// Gives the surface the size the last of the resize events asked for.
    fn settle(&mut self) {
        let Some((width, height)) = self.pending.take() else {
            return;
        };
        if (width, height) == (self.config.width, self.config.height) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn render(&mut self, screen: &[Vec<crate::emulator::Cell>]) -> Result<Timing, String> {
        self.render_marked(screen, 0, 0, 0, 0, None, &mut || {})
    }

    /// `render`, but the grid starts `top` pixels down and `shell` draws the bar in the
    /// same frame. The whole window is cleared, the grid is drawn into the band below the
    /// bar with the render pass's viewport, and the shell is drawn over the clear on top.
    /// `margin` is the empty border the grid keeps from every edge, in pixels. `left` is
    /// the room a left sidebar takes: the viewport starts that much further right.
    /// Then `drawn` runs: the latency probe marks the end of the app's work there, which
    /// is the point upstream's own log reports.
    #[allow(clippy::too_many_arguments)]
    pub fn render_marked(
        &mut self,
        screen: &[Vec<crate::emulator::Cell>],
        top: u32,
        bottom: u32,
        left: u32,
        margin: u32,
        mut shell: Option<&mut crate::ui::shell::Shell>,
        drawn: &mut dyn FnMut(),
    ) -> Result<Timing, String> {
        let build_start = std::time::Instant::now();
        self.settle();
        // The shader turns a pixel into clip space against the area the grid owns, and the
        // pass viewport maps that area onto the window below the bar. Passing the whole
        // window here would squeeze every row by the bar's share, and passing the band
        // with the status bar left out would squeeze them by its share.
        let width = self
            .config
            .width
            .saturating_sub(2 * margin)
            .saturating_sub(left)
            .max(1);
        let band = self
            .config
            .height
            .saturating_sub(top)
            .saturating_sub(bottom)
            .saturating_sub(2 * margin)
            .max(1);
        self.painter
            .prepare(&self.device, &self.queue, width, band, screen);

        let frame = self
            .surface
            .get_current_texture()
            .map_err(|err| format!("cannot get the next frame: {err}"))?;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("grid"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.painter.clear_colour()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            // The grid owns everything below the bar. The shader turns pixels into clip
            // space against the whole surface, so moving the viewport is enough: no
            // offset goes into the shader and the cell geometry does not change.
            let height = self.config.height;
            let top = (top + margin).min(height.saturating_sub(1));
            pass.set_viewport(
                (margin + left) as f32,
                top as f32,
                width as f32,
                band as f32,
                0.0,
                1.0,
            );
            self.painter.record(&mut pass);
        }
        // The shell draws over the band the grid left free, in its own pass on the same
        // view and the same encoder, so the frame is still one submit.
        if let Some(shell) = shell.as_mut() {
            shell.paint(
                &self.device,
                &self.queue,
                &mut encoder,
                &view,
                (self.config.width, self.config.height),
            );
        }
        // A picture of the frame, for looking at the shell on a compositor whose window
        // position cannot be read. It costs one copy and one wait, on that frame only.
        self.frames = self.frames.saturating_add(1);
        let copy = self
            .capture
            .as_ref()
            .filter(|_| shell.is_some() && self.frames >= self.capture_after)
            .map(|path| {
                let (width, height) = (self.config.width, self.config.height);
                let padded = (width * 4).div_ceil(256) * 256;
                let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("capture"),
                    size: u64::from(padded) * u64::from(height),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    wgpu::TexelCopyTextureInfo {
                        texture: &frame.texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(padded),
                            rows_per_image: Some(height),
                        },
                    },
                    wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
                let path = path.clone();
                // BGRA and RGBA both come back from a surface; the picture is RGBA.
                let rgba = matches!(
                    self.config.format,
                    wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb
                );
                (path, buffer, padded, rgba)
            });
        // The marker goes before the submit so it names the same point as upstream's
        // `paint_impl`: our drawing is recorded and handed to the queue, nothing more.
        drawn();
        self.queue.submit(Some(encoder.finish()));
        if let Some((path, buffer, padded, rgba)) = copy {
            let slice = buffer.slice(..);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            let _ = self.device.poll(wgpu::PollType::Wait);
            let data = slice.get_mapped_range();
            let (width, height) = (self.config.width, self.config.height);
            let mut out = Vec::with_capacity((width * height * 4) as usize);
            for row in 0..height {
                let start = (row * padded) as usize;
                let (pixels, _) = data[start..start + (width * 4) as usize].as_chunks::<4>();
                for pixel in pixels {
                    let (r, b) = if rgba {
                        (pixel[0], pixel[2])
                    } else {
                        (pixel[2], pixel[0])
                    };
                    out.extend_from_slice(&[r, pixel[1], b, 255]);
                }
            }
            drop(data);
            buffer.unmap();
            match crate::render::offscreen::write_png(&path, width, height, &out) {
                Ok(()) => eprintln!(
                    "capture: {} at {width}x{height} px, {:?}",
                    path.display(),
                    self.config.format
                ),
                Err(message) => eprintln!("capture: {message}"),
            }
            self.capture = None;
        }

        let cpu_ms = build_start.elapsed().as_secs_f64() * 1000.0;
        let present_start = std::time::Instant::now();
        frame.present();
        let present_ms = present_start.elapsed().as_secs_f64() * 1000.0;
        Ok(Timing { cpu_ms, present_ms })
    }
}
