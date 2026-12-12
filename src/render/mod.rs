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
}

impl Renderer {
    pub fn new(
        window: Arc<Window>,
        backends: wgpu::Backends,
        background: Colour,
        font_size: f32,
        font_family: &str,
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
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        let painter = Painter::new(&device, &queue, format, background, font_size, font_family)?;

        Ok(Self {
            surface,
            device,
            queue,
            config,
            painter,
            adapter_name: format!("{} ({:?})", info.name, info.backend),
        })
    }

    /// The clear colour of the next frame, after a theme change.
    pub fn set_background(&mut self, background: Colour) {
        self.painter.set_background(background);
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    pub fn font_name(&self) -> &str {
        self.painter.font_name()
    }

    /// Rasterises another font and swaps the atlas in place. No surface, device or
    /// window is touched, so the change shows on the next frame. Returns the new
    /// cell size, which decides the grid.
    pub fn set_font(&mut self, font_size: f32, font_family: &str) -> Result<(u32, u32), String> {
        self.painter
            .set_font(&self.device, &self.queue, font_size, font_family)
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

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn render(&mut self, screen: &[Vec<crate::emulator::Cell>]) -> Result<Timing, String> {
        self.render_marked(screen, &mut || {})
    }

    /// `render`, but calls `drawn` when our own drawing is done and before the frame is
    /// handed over. The latency probe uses it to mark the end of the app's work, which is
    /// the point upstream's own log reports.
    pub fn render_marked(
        &mut self,
        screen: &[Vec<crate::emulator::Cell>],
        drawn: &mut dyn FnMut(),
    ) -> Result<Timing, String> {
        let build_start = std::time::Instant::now();
        self.painter.prepare(
            &self.device,
            &self.queue,
            self.config.width,
            self.config.height,
            screen,
        );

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
            self.painter.record(&mut pass);
        }
        // The marker goes before the submit so it names the same point as upstream's
        // `paint_impl`: our drawing is recorded and handed to the queue, nothing more.
        drawn();
        self.queue.submit(Some(encoder.finish()));

        let cpu_ms = build_start.elapsed().as_secs_f64() * 1000.0;
        let present_start = std::time::Instant::now();
        frame.present();
        let present_ms = present_start.elapsed().as_secs_f64() * 1000.0;
        Ok(Timing { cpu_ms, present_ms })
    }
}
