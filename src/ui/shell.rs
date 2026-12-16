//! The egui context of the window shell: events in, one frame of widgets, shapes out.
//!
//! The shell owns the only [`egui::Context`]. The renderer calls [`Shell::paint`] inside
//! the render pass it already records the grid in, so one surface draws both. See
//! ADR 0008.

use winit::event::WindowEvent;
use winit::window::Window;

use crate::config::Config;
use crate::config::Profile;
use crate::config::Snippet;
use crate::emulator::Progress;
use crate::stats::Stats;
use crate::theme::Theme;

use super::context_menu;
use super::palette;
use super::profile_form;
use super::profile_menu;
use super::settings;
use super::sidebar;
use super::snippet_form;
use super::snippet_list;
use super::status_bar;
use super::switcher;
use super::title_bar::{self, Bar, Tab};
use super::Chosen;

/// What waits for the next chord: one action's row in the Keys group, or the key of the
/// snippet the popup changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listen {
    Key(crate::keys::Action),
    Snippet,
}

pub struct Shell {
    context: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    jobs: Vec<egui::ClippedPrimitive>,
    textures: egui::TexturesDelta,
    pixels_per_point: f32,
    /// What the last frame drew, so the next click can be placed in it.
    bar: Bar,
    /// The terminal's own menu, opened by a right press on the grid.
    menu: context_menu::State,
    /// A profile's menu, opened by a right press on its tile.
    profile_menu: profile_menu::State,
    /// The popup that makes a profile, or changes one.
    form: profile_form::State,
    /// The list a press on the snippets tile opens.
    snippets: snippet_list::State,
    /// The popup that makes a snippet, or changes one.
    snippet_form: snippet_form::State,
    /// The search list over every window action.
    palette: palette::State,
    /// The list of tabs shown while `Ctrl+Tab` walks them.
    switcher: switcher::State,
    /// The settings panel at the bottom-left of the window.
    settings: settings::State,
    /// The faces the two layers draw with: the bar's, then the grid's. They are printed
    /// once, so a machine that resolves a different face than the config names says so.
    faces: (String, String),
    /// Every family the machine has, for the settings panel's font chooser.
    families: Vec<String>,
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
            menu: context_menu::State::default(),
            profile_menu: profile_menu::State::default(),
            form: profile_form::State::default(),
            snippets: snippet_list::State::default(),
            snippet_form: snippet_form::State::default(),
            palette: palette::State::default(),
            switcher: switcher::State::default(),
            settings: settings::State::default(),
            families: crate::font::families(),
            faces,
            timing: std::env::var_os("TRYBIT_SHELL_TIMING").is_some(),
        }
    }

    /// Gives the event to egui and says whether egui used it. What it used does not reach
    /// the terminal.
    ///
    /// The keyboard is the terminal's, so a key event reaches egui only while a text field
    /// of the shell has the focus: egui-winit consumes Tab always, because Tab moves egui's
    /// own focus to its first button, and from that moment every key is consumed. A
    /// terminal that loses its keys to a title bar is a terminal that stopped working.
    /// [`Shell::typing`] is the one answer to both.
    pub fn on_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        // A key the shell waits for as a chord is not egui's either: the app catches it,
        // so a text field under it must not take it as well.
        if matches!(
            event,
            WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_)
        ) && (!self.typing() || self.listening().is_some())
        {
            return false;
        }
        let response = self.state.on_window_event(window, event);
        if response.repaint {
            // A hover that moved, or a wheel over the strip, needs the next frame even
            // when egui did not use the event: the bar's own reading of it is the picture.
            self.context.request_repaint();
        }
        response.consumed
    }

    /// Runs one frame of the bar, the sidebar, the settings panel, the popups and the
    /// terminal's menu, and answers what a click did.
    #[allow(clippy::too_many_arguments)]
    pub fn run(
        &mut self,
        window: &Window,
        config: &Config,
        theme: &Theme,
        tabs: &[Tab],
        stats: &Stats,
        progress: Progress,
        scroll: Option<usize>,
        focus: Option<egui::Rect>,
        menu: &context_menu::Menu<'_>,
        sidebar: &mut sidebar::Sidebar,
        rows: &[sidebar::Row<'_>],
        profile: Option<&str>,
    ) -> Option<Chosen> {
        let started = std::time::Instant::now();
        // The snippet list's two groups: the active profile's snippets, then the ones that
        // belong to no profile and run in any terminal.
        let mine: Vec<snippet_list::Row<'_>> = match profile {
            Some(name) => config
                .snippets
                .iter()
                .enumerate()
                .filter(|(_, snippet)| snippet.pins.iter().any(|pin| pin == name))
                .map(|(index, snippet)| snippet_list::Row {
                    index,
                    name: &snippet.name,
                    text: &snippet.text,
                })
                .collect(),
            None => Vec::new(),
        };
        let global: Vec<snippet_list::Row<'_>> = config
            .snippets
            .iter()
            .enumerate()
            .filter(|(_, snippet)| snippet.pins.is_empty())
            .map(|(index, snippet)| snippet_list::Row {
                index,
                name: &snippet.name,
                text: &snippet.text,
            })
            .collect();
        let input = self.state.take_egui_input(window);
        let mut chosen = None;
        let output = self.context.run(input, |ctx| {
            // A band that is switched off is not drawn either, not only not reserved: a
            // hidden bar that still draws is the switch that looks broken.
            if config.tab_bar {
                if let Some(action) = title_bar::show(ctx, theme, tabs, &mut self.bar) {
                    chosen = Some(Chosen::Bar(action));
                }
            }
            // The sidebar comes before the status bar: the column runs to the window's
            // floor, and the band fills only the room to its left.
            if let Some(event) = sidebar.show(ctx, theme, rows) {
                chosen = Some(Chosen::Sidebar(event));
            }
            // The focused pane of a split gets a line in the accent, so the focus is
            // visible even when the program hides the cursor.
            if let Some(rect) = focus {
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Middle,
                    egui::Id::new("focus-marker"),
                ));
                painter.rect_stroke(
                    rect.shrink(1.0),
                    egui::CornerRadius::same(2),
                    egui::Stroke::new(2.0_f32, colour(theme.ui.accent)),
                    egui::StrokeKind::Inside,
                );
            }
            if config.status_bar {
                status_bar::show(
                    ctx,
                    theme,
                    stats,
                    progress,
                    scroll,
                    &config.status,
                    config.status_style,
                );
            }
            // The panel covers the window, so the menus and the popups are drawn over
            // it, not under it.
            if let Some(change) = self.settings.show(ctx, theme, config, &self.families) {
                chosen = Some(Chosen::Settings(change));
            }
            if let Some(item) = self.menu.show(ctx, theme, menu) {
                chosen = Some(Chosen::Terminal(item));
            }
            if let Some(item) = self.profile_menu.show(ctx, theme) {
                chosen = Some(Chosen::ProfileMenu(item));
            }
            if let Some(answer) = self.form.show(ctx, theme, &config.profiles) {
                chosen = Some(Chosen::Profile(answer));
            }
            if let Some(event) = self.snippets.show(ctx, theme, &mine, &global, profile) {
                chosen = Some(Chosen::Snippets(event));
            }
            if let Some(answer) =
                self.snippet_form
                    .show(ctx, theme, &config.profiles, &config.snippets)
            {
                chosen = Some(Chosen::Snippet(answer));
            }
            // The palette is drawn last: it sits over every other surface while it is out.
            if let Some(action) = self.palette.show(ctx, theme, config, tabs) {
                chosen = Some(Chosen::Palette(action));
            }
            // The switcher sits over the palette's place while `Ctrl+Tab` walks the tabs.
            if let Some(index) = self.switcher.show(ctx, theme, tabs) {
                chosen = Some(Chosen::Switcher(index));
            }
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
        chosen
    }

    /// Opens the terminal's menu at `at`, a point in logical pixels.
    pub fn open_terminal_menu(&mut self, at: egui::Pos2) {
        self.menu.open(at);
        self.context.request_repaint();
    }

    /// Opens a profile's menu at `at`, a point in logical pixels.
    pub fn open_profile_menu(&mut self, index: usize, at: egui::Pos2) {
        self.profile_menu.open(index, at);
        self.context.request_repaint();
    }

    /// Opens the popup that makes a profile.
    pub fn open_new_profile(&mut self) {
        self.form.open_new();
        self.context.request_repaint();
    }

    /// Opens the popup on the profile at `index`.
    pub fn open_edit_profile(&mut self, index: usize, profile: &Profile) {
        self.form.open_edit(index, profile);
        self.context.request_repaint();
    }

    /// Opens the snippet list at `at`, a point in logical pixels, or closes it when the
    /// snippets tile is pressed a second time.
    pub fn toggle_snippet_list(&mut self, at: egui::Pos2) {
        if self.snippets.is_open() {
            self.snippets.close();
        } else {
            self.snippets.open(at);
        }
        self.context.request_repaint();
    }

    /// Opens the popup that makes a snippet.
    pub fn open_new_snippet(&mut self) {
        self.snippet_form.open_new();
        self.context.request_repaint();
    }

    /// Opens the popup on the snippet at `index`.
    pub fn open_edit_snippet(&mut self, index: usize, snippet: &Snippet) {
        self.snippet_form.open_edit(index, snippet);
        self.context.request_repaint();
    }

    /// Shows the tab switcher with the tab at `active` lit, as `Ctrl+Tab` walks them.
    pub fn follow_tabs(&mut self, active: usize, count: usize) {
        self.switcher.follow(active, count);
        self.context.request_repaint();
    }

    /// Puts the tab switcher away: the Ctrl key that walked it was let go.
    pub fn close_switcher(&mut self) {
        self.switcher.close();
        self.context.request_repaint();
    }

    /// True while the tab switcher is out.
    pub fn switcher_open(&self) -> bool {
        self.switcher.is_open()
    }

    /// Opens the command palette, or closes it when it is already out.
    pub fn toggle_palette(&mut self) {
        if self.palette.is_open() {
            self.palette.close();
        } else {
            self.palette.open();
        }
        self.context.request_repaint();
    }

    /// Opens or closes the settings panel.
    pub fn toggle_settings(&mut self) {
        self.settings.toggle();
        self.context.request_repaint();
    }

    /// True while a menu is open: the terminal's, a profile's, or the bar's own on a desk
    /// that draws no window menu.
    pub fn menu_open(&self) -> bool {
        self.menu.is_open()
            || self.profile_menu.is_open()
            || self.form.is_open()
            || self.snippets.is_open()
            || self.snippet_form.is_open()
            || self.palette.is_open()
            || self.bar.menu_open()
    }

    /// True while the settings panel is out, or coming out: it takes Escape.
    pub fn settings_open(&self) -> bool {
        self.settings.is_open()
    }

    /// What waits for the next chord, if anything does.
    pub fn listening(&self) -> Option<Listen> {
        if self.snippet_form.listening() {
            Some(Listen::Snippet)
        } else {
            self.settings.listening().map(Listen::Key)
        }
    }

    /// Stops whatever waits for a chord. `why` is the word about a chord already taken:
    /// the settings panel shows it under the rows, and the snippet popup beside its key.
    pub fn stop_listening(&mut self, why: Option<String>) {
        if self.settings.listening().is_some() {
            self.settings.stop_listening(why.clone());
        }
        if self.snippet_form.listening() {
            match why {
                Some(why) => self.snippet_form.refuse_key(why),
                None => self.snippet_form.set_key(None),
            }
        }
        self.context.request_repaint();
    }

    /// Gives the snippet popup the chord the window caught, and stops it listening.
    pub fn set_snippet_key(&mut self, chord: String) {
        self.snippet_form.set_key(Some(chord));
        self.context.request_repaint();
    }

    /// The snippet the popup changes, if it changes one.
    pub fn snippet_editing(&self) -> Option<usize> {
        self.snippet_form.editing()
    }

    /// True while the settings panel's surface covers `at`, in logical points. The app asks
    /// before it gives a press to the grid, because the panel is drawn across the grid's
    /// right side and a press on it is the panel's own.
    pub fn settings_covers(&self, at: egui::Pos2) -> bool {
        self.settings.covers(at, self.context.screen_rect())
    }

    /// True while a text field of the shell has the keys, or a popup is open: then egui
    /// gets the keyboard, and the terminal does not.
    pub fn typing(&self) -> bool {
        self.form.is_open()
            || self.snippet_form.is_open()
            || self.palette.is_open()
            || self.context.wants_keyboard_input()
    }

    /// Closes every menu, popup and the settings panel, as Escape does.
    pub fn close_menu(&mut self) {
        self.menu.close();
        self.profile_menu.close();
        self.form.close();
        self.snippets.close();
        self.snippet_form.close();
        self.palette.close();
        self.switcher.close();
        self.settings.close();
        self.bar.close_menu();
        self.context.request_repaint();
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
        self.families = crate::font::families();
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

fn colour(colour: crate::colour::Colour) -> egui::Color32 {
    egui::Color32::from_rgb(colour.r, colour.g, colour.b)
}
