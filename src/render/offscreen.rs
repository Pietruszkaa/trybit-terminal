//! Renders a grid without a window, reads the pixels back, and writes or reads a PNG.
//!
//! This is how the picture can be looked at on a machine with no screenshot tool,
//! and how `tests/golden.rs` fails when the font or the atlas changes.

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use crate::emulator::Colour;
use crate::font::Fonts;
use crate::render::painter::Painter;

/// Bytes per row must be a multiple of this for a texture-to-buffer copy.
const COPY_ALIGNMENT: u32 = 256;

pub struct Offscreen {
    device: wgpu::Device,
    queue: wgpu::Queue,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    padded_bytes_per_row: u32,
    painter: Painter,
    cols: u32,
    rows: u32,
    width: u32,
    height: u32,
}

impl Offscreen {
    /// Builds a renderer whose target is `cols` x `rows` cells of the current font.
    pub fn new_grid(cols: u32, rows: u32, background: Colour) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .map_err(|err| format!("no usable adapter for offscreen rendering: {err}"))?;
        // The same limits as the window path, so an offscreen frame can be as large
        // as a windowed one and the two paths agree on what they can draw.
        let limits = super::device_limits(&adapter);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("trybit-offscreen"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            memory_hints: Default::default(),
            trace: wgpu::Trace::Off,
        }))
        .map_err(|err| format!("no usable device for offscreen rendering: {err}"))?;

        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let painter = Painter::new(&device, &queue, format, background, 15.0, &Fonts::default())?;
        let (cell_w, cell_h) = painter.cell_size();
        let width = cols * cell_w;
        let height = rows * cell_h;

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen-target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let padded_bytes_per_row = (width * 4).div_ceil(COPY_ALIGNMENT) * COPY_ALIGNMENT;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen-readback"),
            size: u64::from(padded_bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Ok(Self {
            device,
            queue,
            texture,
            view,
            readback,
            padded_bytes_per_row,
            painter,
            cols,
            rows,
            width,
            height,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// True when the atlas still has glyphs to rasterise: render again to see them.
    pub fn pending(&self) -> bool {
        self.painter.pending()
    }

    pub fn cell_size(&self) -> (u32, u32) {
        self.painter.cell_size()
    }

    /// The same font change the window takes, on a target that is rebuilt for the new
    /// cell size so the picture stays `cols` x `rows` cells.
    pub fn set_font(&mut self, font_size: f32, font_family: &str) -> Result<(u32, u32), String> {
        let fonts = Fonts {
            family: font_family.to_string(),
            ..Fonts::default()
        };
        let cell = self
            .painter
            .set_font(&self.device, &self.queue, font_size, &fonts)?;
        self.width = self.cols * cell.0;
        self.height = self.rows * cell.1;
        let (texture, view) = self.make_target();
        self.texture = texture;
        self.view = view;
        self.padded_bytes_per_row = (self.width * 4).div_ceil(COPY_ALIGNMENT) * COPY_ALIGNMENT;
        self.readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("offscreen-readback"),
            size: u64::from(self.padded_bytes_per_row) * u64::from(self.height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(cell)
    }

    fn make_target(&self) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen-target"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    pub fn font_name(&self) -> &str {
        self.painter.font_name()
    }

    pub fn quads(&self) -> u32 {
        self.painter.quads()
    }

    /// Draws one frame and returns the pixels as RGBA8, row by row, with no padding.
    pub fn render(&mut self, screen: &[Vec<crate::emulator::Cell>]) -> Result<Vec<u8>, String> {
        self.painter
            .prepare(&self.device, &self.queue, self.width, self.height, screen);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("offscreen"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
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
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::Wait)
            .map_err(|err| format!("the readback never finished: {err}"))?;

        let padded = slice.get_mapped_range();
        let row_bytes = (self.width * 4) as usize;
        let mut pixels = Vec::with_capacity(row_bytes * self.height as usize);
        for row in 0..self.height as usize {
            let start = row * self.padded_bytes_per_row as usize;
            pixels.extend_from_slice(&padded[start..start + row_bytes]);
        }
        drop(padded);
        self.readback.unmap();
        Ok(pixels)
    }
}

/// Writes RGBA8 pixels as a PNG file.
pub fn write_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    let file = File::create(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|err| format!("{}: {err}", path.display()))?;
    writer
        .write_image_data(rgba)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(())
}

/// Reads a PNG back as RGBA8, with 16-bit and palette images expanded to 8-bit RGBA.
pub fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let file = File::open(path).map_err(|err| format!("{}: {err}", path.display()))?;
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|err| format!("{}: {err}", path.display()))?;
    let mut buffer = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|err| format!("{}: {err}", path.display()))?;
    buffer.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
            .collect(),
        other => {
            return Err(format!(
                "{}: colour type {other:?} is not supported",
                path.display()
            ))
        }
    };
    Ok((info.width, info.height, rgba))
}
