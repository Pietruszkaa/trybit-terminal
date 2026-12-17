//! The drawing work shared by the window and the offscreen renderer: one atlas,
//! one pipeline, one instance buffer.

use crate::emulator::{Cell, Colour, CursorShape};
use crate::font::Fonts;
use crate::render::atlas::{Atlas, GlyphKey};

const SHADER: &str = r#"
struct Uniforms {
    viewport: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var atlas_tex: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

struct Instance {
    @location(0) rect: vec4<f32>,
    @location(1) uv: vec4<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );
    let corner = corners[index];
    let px = instance.rect.xy + corner * instance.rect.zw;
    var out: VertexOut;
    out.position = vec4<f32>(
        px.x / u.viewport.x * 2.0 - 1.0,
        1.0 - px.y / u.viewport.y * 2.0,
        0.0,
        1.0,
    );
    out.uv = mix(instance.uv.xy, instance.uv.zw, corner);
    out.color = instance.color;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(atlas_tex, atlas_sampler, in.uv).a;
    return in.color * coverage;
}
"#;

pub struct Painter {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    capacity: usize,
    uniform: wgpu::Buffer,
    atlas: Atlas,
    /// The atlas generation that is on the GPU; a new one means a new upload.
    uploaded: u64,
    /// True when the atlas still has characters to rasterise for the next frame.
    pending: bool,
    /// Kept so a font change can make a new bind group for the new atlas texture.
    layout: wgpu::BindGroupLayout,
    background: Colour,
    quads: u32,
    /// Reused quad lists, so a frame does not allocate new ones every time.
    scratch: Vec<[f32; 12]>,
    foreground: Vec<[f32; 12]>,
    /// The viewport size last written to the uniform buffer.
    viewport: (u32, u32),
}

impl Painter {
    /// `background` is the colour of a cell with no background of its own. The
    /// target is cleared to it, and a cell with that colour draws no quad.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        background: Colour,
        font_size: f32,
        fonts: &Fonts,
    ) -> Result<Self, String> {
        let atlas = Atlas::build(font_size, fonts)?;
        let view = atlas_texture(device, queue, &atlas);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("painter"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = atlas_bind_group(device, &bind_group_layout, &uniform, &view);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("painter"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("painter"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("painter"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 48,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &[
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 0,
                            shader_location: 0,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 16,
                            shader_location: 1,
                        },
                        wgpu::VertexAttribute {
                            format: wgpu::VertexFormat::Float32x4,
                            offset: 32,
                            shader_location: 2,
                        },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // The shader returns the tint already multiplied by the glyph's coverage, so
                    // a premultiplied blend draws the edge once. The plain alpha blend
                    // would multiply it twice and every edge came out too dark.
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let capacity = 80 * 24 * 4;
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (capacity * 48) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let uploaded = atlas.generation;
        Ok(Self {
            pipeline,
            bind_group,
            instances,
            capacity,
            uniform,
            atlas,
            uploaded,
            pending: false,
            layout: bind_group_layout,
            background,
            quads: 0,
            scratch: Vec::new(),
            foreground: Vec::new(),
            viewport: (0, 0),
        })
    }

    /// Rasterises the font again and swaps the atlas in place: the pipeline, the
    /// surface and the window stay as they are. Returns the new cell size, which is
    /// what decides the grid. A font the system does not have falls back to its
    /// monospace face, exactly as at start.
    pub fn set_font(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        font_size: f32,
        fonts: &Fonts,
    ) -> Result<(u32, u32), String> {
        let atlas = Atlas::build(font_size, fonts)?;
        let view = atlas_texture(device, queue, &atlas);
        let bind_group = atlas_bind_group(device, &self.layout, &self.uniform, &view);
        self.bind_group = bind_group;
        self.uploaded = atlas.generation;
        self.atlas = atlas;
        Ok(self.cell_size())
    }

    /// True when the next frame still has glyphs to rasterise.
    pub fn pending(&self) -> bool {
        self.pending
    }

    pub fn cell_size(&self) -> (u32, u32) {
        (self.atlas.cell_w, self.atlas.cell_h)
    }

    pub fn font_name(&self) -> &str {
        &self.atlas.font_name
    }

    /// The font database the shell shares with the atlas.
    pub fn database(&self) -> &fontdb::Database {
        self.atlas.database()
    }

    /// The primary face as a sentence: the family, the cut, and where it came from.
    pub fn face(&self) -> &str {
        &self.atlas.face
    }

    /// The bold face as a sentence, or `None` when the family has no bold cut.
    pub fn bold_face(&self) -> Option<&str> {
        self.atlas.bold_face.as_deref()
    }

    pub fn quads(&self) -> u32 {
        self.quads
    }

    /// Draws the grid on a new background from the next frame.
    pub fn set_background(&mut self, background: Colour) {
        self.background = background;
    }

    pub fn background(&self) -> Colour {
        self.background
    }

    /// The colour to clear a target with. Cells that use it draw nothing.
    pub fn clear_colour(&self) -> wgpu::Color {
        let [r, g, b, a] = self.background.rgba_f64();
        wgpu::Color { r, g, b, a }
    }

    /// Builds the quads for one frame and uploads them. Cheap enough to call
    /// every frame at 80x24; the damage model arrives in phase 4.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        screen: &[Vec<Cell>],
    ) {
        if self.viewport != (width, height) {
            queue.write_buffer(
                &self.uniform,
                0,
                bytemuck::cast_slice(&[width as f32, height as f32]),
            );
            self.viewport = (width, height);
        }
        // A character the atlas does not have yet is rasterised here, and the texture is
        // uploaded again when the pixels moved: the atlas grows as the screen asks for it.
        self.atlas.ensure(screen.iter().flat_map(|row| {
            row.iter()
                .filter(|cell| cell.ch != ' ')
                .map(|cell| GlyphKey {
                    ch: cell.ch,
                    italic: cell.italic,
                    bold: cell.bold,
                })
        }));
        self.pending = self.atlas.pending();
        if self.uploaded != self.atlas.generation {
            let view = atlas_texture(device, queue, &self.atlas);
            self.bind_group = atlas_bind_group(device, &self.layout, &self.uniform, &view);
            self.uploaded = self.atlas.generation;
        }
        self.build_instances(screen);
        self.quads = self.scratch.len() as u32;
        if self.scratch.len() > self.capacity {
            self.capacity = self.scratch.len().next_power_of_two();
            self.instances = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: (self.capacity * 48) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        if !self.scratch.is_empty() {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(&self.scratch));
        }
    }

    pub fn record(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.draw(0..6, 0..self.quads);
    }

    fn build_instances(&mut self, screen: &[Vec<Cell>]) {
        let cell_w = self.atlas.cell_w as f32;
        let cell_h = self.atlas.cell_h as f32;
        let solid = self.atlas.solid_uv();
        let solid_rect = [solid[0], solid[1], solid[0], solid[1]];
        let pad = self.atlas.pad as f32;
        let box_w = self.atlas.box_w as f32;
        let box_h = self.atlas.box_h as f32;
        let background = self.background;
        let mut backgrounds = std::mem::take(&mut self.scratch);
        backgrounds.clear();
        let mut foreground = std::mem::take(&mut self.foreground);
        foreground.clear();
        let atlas = &self.atlas;
        // One pass over the screen. Backgrounds go in `backgrounds` and glyphs and
        // underlines in `foreground`, so every background still draws first and a
        // glyph keeps the padding it draws past its cell. Blank cells do nothing.
        for (row, line) in screen.iter().enumerate() {
            let y = row as f32 * cell_h;
            for (col, cell) in line.iter().enumerate() {
                let custom_bg = cell.bg != background;
                if !custom_bg && cell.ch == ' ' && !cell.underline && cell.cursor.is_none() {
                    continue;
                }
                let x = col as f32 * cell_w;
                if custom_bg {
                    push_quad(
                        &mut backgrounds,
                        [x, y, cell_w, cell_h],
                        solid_rect,
                        cell.bg.rgba(),
                    );
                }
                if cell.ch != ' ' {
                    let key = GlyphKey {
                        ch: cell.ch,
                        italic: cell.italic,
                        bold: cell.bold,
                    };
                    if let Some(uv) = atlas.uv(key) {
                        let ink = cell.fg.rgba();
                        push_quad(&mut foreground, [x - pad, y - pad, box_w, box_h], uv, ink);
                        if atlas.faux(key) {
                            // Faux bold: the same glyph one pixel to the right, which
                            // thickens every stroke without a second rasterisation. A real
                            // bold face is drawn once, with its own shapes.
                            push_quad(
                                &mut foreground,
                                [x - pad + 1.0, y - pad, box_w, box_h],
                                uv,
                                ink,
                            );
                        }
                    }
                }
                if cell.underline {
                    let thickness = 1.0f32.max((cell_h * 0.08).round());
                    push_quad(
                        &mut foreground,
                        [x, y + cell_h - thickness, cell_w, thickness],
                        solid_rect,
                        cell.fg.rgba(),
                    );
                }
                if let Some(mark) = cell.cursor {
                    match mark.shape {
                        CursorShape::Block => push_quad(
                            &mut foreground,
                            [x, y, cell_w, cell_h],
                            solid_rect,
                            mark.colour.rgba(),
                        ),
                        CursorShape::Bar => {
                            let width = 2.0f32.max((cell_w * 0.14).round());
                            push_quad(
                                &mut foreground,
                                [x, y, width, cell_h],
                                solid_rect,
                                mark.colour.rgba(),
                            );
                        }
                        CursorShape::Underline => {
                            let thickness = 2.0f32.max((cell_h * 0.1).round());
                            push_quad(
                                &mut foreground,
                                [x, y + cell_h - thickness, cell_w, thickness],
                                solid_rect,
                                mark.colour.rgba(),
                            );
                        }
                    }
                }
            }
        }
        backgrounds.extend_from_slice(&foreground);
        self.scratch = backgrounds;
        self.foreground = foreground;
    }
}

fn push_quad(out: &mut Vec<[f32; 12]>, rect: [f32; 4], uv: [f32; 4], color: [f32; 4]) {
    out.push([
        rect[0], rect[1], rect[2], rect[3], uv[0], uv[1], uv[2], uv[3], color[0], color[1],
        color[2], color[3],
    ]);
}

/// The atlas as a texture view: one RGBA image, written once per font.
fn atlas_texture(device: &wgpu::Device, queue: &wgpu::Queue, atlas: &Atlas) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glyph-atlas"),
        size: wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &atlas.data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * atlas.width),
            rows_per_image: Some(atlas.height),
        },
        wgpu::Extent3d {
            width: atlas.width,
            height: atlas.height,
            depth_or_array_layers: 1,
        },
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// The bind group that ties the uniform, the atlas view and its sampler together.
fn atlas_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform: &wgpu::Buffer,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Nearest,
        min_filter: wgpu::FilterMode::Nearest,
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("painter"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    })
}
