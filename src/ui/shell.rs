//! The egui context of the window shell: events in, one frame of widgets, shapes out.
//!
//! The shell owns the only [`egui::Context`]. The renderer calls [`Shell::paint`] inside
//! the render pass it already records the grid in, so one surface draws both. See
//! ADR 0008.

use winit::event::WindowEvent;
use winit::window::Window;

use crate::config::Status;
use crate::emulator::Progress;
use crate::stats::Stats;
use crate::theme::Theme;

use super::status_bar;
use super::title_bar::{self, Action, Bar, Tab};

pub struct Shell {
    context: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    jobs: Vec<egui::ClippedPrimitive>,
    textures: egui::TexturesDelta,
    pixels_per_point: f32,
    /// What the last frame drew, so the next click can be placed in it.
    bar: Bar,
    /// The faces the two layers draw with: the bar's, then the grid's. They are printed
    /// once, so a machine that resolves a different face than the config names says so.
    faces: (String, String),
    /// `TRYBIT_SHELL_TIMING`: print what one shell frame costs. Off by default, and it
    /// only prints, so the frame it measures is the frame the window draws.
    timing: bool,
}

impl Shell {
    pub fn new(
        window: &Window,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        scale: f64,
        font_family: &str,
    ) -> Self {
        let context = egui::Context::default();
        let faces = set_font(&context, font_family);
        let state = egui_winit::State::new(
            context.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(scale as f32),
            window.theme(),
            None,
        );
        let renderer = egui_wgpu::Renderer::new(device, format, None, 1, false);
        Self {
            context,
            state,
            renderer,
            jobs: Vec::new(),
            textures: egui::TexturesDelta::default(),
            pixels_per_point: scale as f32,
            bar: Bar::default(),
            faces,
            timing: std::env::var_os("TRYBIT_SHELL_TIMING").is_some(),
        }
    }

    /// Gives the event to egui and says whether egui used it. What it used does not reach
    /// the terminal, which is what a text field in the settings panel will need.
    pub fn on_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        let response = self.state.on_window_event(window, event);
        if response.repaint {
            // A hover that moved, or a wheel over the strip, needs the next frame even
            // when egui did not use the event: the bar's own reading of it is the picture.
            self.context.request_repaint();
        }
        response.consumed
    }

    /// Runs one frame of the bar and answers what a click there did.
    pub fn run(
        &mut self,
        window: &Window,
        theme: &Theme,
        tabs: &[Tab],
        stats: &Stats,
        progress: Progress,
        status: &Status,
    ) -> Option<Action> {
        let started = std::time::Instant::now();
        let input = self.state.take_egui_input(window);
        let mut action = None;
        let output = self.context.run(input, |ctx| {
            action = title_bar::show(ctx, theme, tabs, &mut self.bar);
            status_bar::show(ctx, theme, stats, progress, status);
        });
        self.state
            .handle_platform_output(window, output.platform_output);
        self.pixels_per_point = output.pixels_per_point;
        self.jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        self.textures.append(output.textures_delta);
        if self.timing {
            eprintln!(
                "shell: {:.0} us, {} shapes, {} textures in, {} out, repaint {}, time {:.3}",
                started.elapsed().as_secs_f64() * 1e6,
                self.jobs.len(),
                self.textures.set.len(),
                self.textures.free.len(),
                self.context.has_requested_repaint(),
                self.context.input(|input| input.time),
            );
        }
        action
    }

    /// The face the bar's words use, and the face the grid uses.
    pub fn faces(&self) -> (&str, &str) {
        (&self.faces.0, &self.faces.1)
    }

    /// Tells the bar that a tab closed, so the rest keep their width for a moment rather
    /// than widening under the hand that closed it.
    pub fn note_closed(&mut self) {
        self.bar.note_closed();
    }

    /// Says whether the desktop has a window menu of its own, which a right press on the
    /// bar asks for instead of drawing ours.
    pub fn set_system_menu(&mut self, on: bool) {
        self.bar.system_menu = on;
    }

    /// Rasterises the shell's text again in another family, after a config change.
    pub fn set_font(&mut self, font_family: &str) {
        self.faces = set_font(&self.context, font_family);
    }

    /// True when egui asked for another frame: an animation, or a hover that moved.
    pub fn wants_repaint(&self) -> bool {
        self.context.has_requested_repaint()
    }

    /// Draws the frame egui last built, into the pass the grid is already in.
    pub fn paint(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [size.0.max(1), size.1.max(1)],
            pixels_per_point: self.pixels_per_point,
        };
        for (id, delta) in &self.textures.set {
            self.renderer.update_texture(device, queue, *id, delta);
        }
        self.renderer
            .update_buffers(device, queue, encoder, &self.jobs, &screen);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shell"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let mut pass = pass.forget_lifetime();
        self.renderer.render(&mut pass, &self.jobs, &screen);
        drop(pass);
        for id in &self.textures.free {
            self.renderer.free_texture(id);
        }
        self.textures.set.clear();
        self.textures.free.clear();
    }
}

/// A fresh context whose text is the terminal's own face, as the window builds it. The
/// tests use this too, so the bar they click is measured with a real font.
pub fn context(font_family: &str) -> egui::Context {
    let context = egui::Context::default();
    set_font(&context, font_family);
    context
}

/// The terminal's own face, found the same way the atlas finds it: the family the config
/// names, else the system's monospace face, with its name so the log can say which.
fn face(family: &str) -> Option<(String, Vec<u8>)> {
    let db = crate::font::database();
    // An empty family is the bundled face: the generic family is answered from a set with
    // no order, and a bar in another face on the next run is a bug.
    let bundled = fontdb::Family::Name(crate::font::BUNDLED_FAMILY);
    let families: &[fontdb::Family] = if family.trim().is_empty() {
        &[bundled, fontdb::Family::Monospace]
    } else {
        &[
            fontdb::Family::Name(family),
            bundled,
            fontdb::Family::Monospace,
        ]
    };
    let query = fontdb::Query {
        families,
        weight: fontdb::Weight::NORMAL,
        stretch: fontdb::Stretch::Normal,
        style: fontdb::Style::Normal,
    };
    // The named family, then the generic ones, then any face at all: a display with no
    // monospace family still gets text in the bar rather than none.
    // The bundle is the bytes in this binary, whatever else the disk calls that family.
    let id = crate::font::is_bundled(family)
        .then(|| crate::font::bundled_face(&db))
        .flatten()
        .or_else(|| db.query(&query))
        .or_else(|| db.faces().next().map(|face| face.id))?;
    named_face(&db, id)
}

/// The desktop's own UI face, so the bar's words look like the rest of the desktop rather
/// than like the terminal. The generic sans family is asked first; a database that answers
/// nothing for it is asked for the families a desktop most often has by name.
fn ui_face() -> Option<(String, Vec<u8>)> {
    const NAMED: [&str; 4] = ["Noto Sans", "DejaVu Sans", "Liberation Sans", "Cantarell"];
    let db = crate::font::database();
    let generic = [fontdb::Family::SansSerif];
    let named: Vec<fontdb::Family> = NAMED
        .iter()
        .map(|name| fontdb::Family::Name(name))
        .collect();
    for families in [&generic[..], &named[..]] {
        let query = fontdb::Query {
            families,
            weight: fontdb::Weight::NORMAL,
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        if let Some(found) = db.query(&query).and_then(|id| named_face(&db, id)) {
            return Some(found);
        }
    }
    None
}

/// The family name and the bytes of the face with this id.
fn named_face(db: &fontdb::Database, id: fontdb::ID) -> Option<(String, Vec<u8>)> {
    let name = db.face(id)?.families.first()?.0.clone();
    let bytes = db.with_face_data(id, |data, _index| data.to_vec())?;
    Some((name, bytes))
}

/// Gives egui two families: the desktop's own face for the bar's words, and the
/// terminal's for anything that must line up with the grid. Without this the shell has no
/// font at all, because egui's own fonts are switched off (ADR 0008).
fn set_font(context: &egui::Context, family: &str) -> (String, String) {
    let Some((terminal_name, bytes)) = face(family) else {
        eprintln!("config: no font face for the shell, its text stays off");
        return (String::new(), String::new());
    };
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert(
        "terminal".to_owned(),
        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
    );
    let (ui, ui_name) = match ui_face() {
        Some((name, bytes)) => {
            fonts.font_data.insert(
                "ui".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            ("ui", name)
        }
        None => ("terminal", terminal_name.clone()),
    };
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push(ui.to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .push("terminal".to_owned());
    context.set_fonts(fonts);
    (ui_name, terminal_name)
}
