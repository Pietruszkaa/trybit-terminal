//! The egui context of the window shell: events in, one frame of widgets, shapes out.
//!
//! The shell owns the only [`egui::Context`]. The renderer calls [`Shell::paint`] inside
//! the render pass it already records the grid in, so one surface draws both. See
//! ADR 0008.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use winit::event::{ElementState, WindowEvent};
use winit::window::Window;

use crate::config::{Config, Overrides, Profile, Snippet};
use crate::emulator::Progress;
use crate::stats::Stats;
use crate::theme::Theme;

use super::context_menu;
use super::controls::snackbar;
use super::corners;
use super::material::space;
use super::palette;
use super::profile_form;
use super::profile_menu;
use super::session_notice;
use super::settings;
use super::sidebar;
use super::snippet_form;
use super::snippet_list;
use super::snippet_palette;
use super::status_bar;
use super::style;
use super::switcher;
use super::title_bar::{self, Bar, Tab};
use super::walkthrough::{self, model::Tag};
use super::Chosen;

/// What waits for the next chord: one action's row in the Keybinds group, or the key of the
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
    /// The search list over the snippets that run in the active profile.
    snippet_palette: snippet_palette::State,
    /// The list of tabs shown while `Ctrl+Tab` walks them.
    switcher: switcher::State,
    /// The settings panel at the right edge of the window.
    settings: settings::State,
    /// The startup notice for a session file that could not be restored.
    session_notice: session_notice::State,
    /// The walkthrough runner: card, live regions, marks.
    walkthrough: walkthrough::State,
    /// The pointer's last logical position, so the scrim can stop a press before egui
    /// sees it.
    pointer: Option<egui::Pos2>,
    /// The shared snackbar at the bottom center.
    snackbar: snackbar::Snackbar,
    /// The faces the two layers draw with: the bar's, then the grid's. They are printed
    /// once, so a machine that resolves a different face than the config names says so.
    faces: (String, String),
    /// Every family the machine has, for the settings panel's font chooser.
    families: Vec<String>,
    /// `TRYBIT_SHELL_TIMING`: print what one shell frame costs. Off by default, and it
    /// only prints, so the frame it measures is the frame the window draws.
    timing: bool,
    /// Fingerprint of the inputs the last egui frame was built from. An echo frame
    /// changes only the grid, so the bar, sidebar and status band keep their frame.
    frame: Option<u64>,
    /// True until the egui vertex buffers are written for the current shell frame.
    buffers_stale: bool,
    /// The screen the egui vertex buffers were written for.
    buffers_for: Option<([u32; 2], f32)>,
}

fn hash_rect<H: Hasher>(state: &mut H, rect: egui::Rect) {
    rect.min.x.to_bits().hash(state);
    rect.min.y.to_bits().hash(state);
    rect.max.x.to_bits().hash(state);
    rect.max.y.to_bits().hash(state);
}

fn hash_optional_rect<H: Hasher>(state: &mut H, rect: Option<egui::Rect>) {
    match rect {
        Some(rect) => {
            true.hash(state);
            hash_rect(state, rect);
        }
        None => false.hash(state),
    }
}

fn hash_progress<H: Hasher>(state: &mut H, progress: Progress) {
    match progress {
        Progress::None => 0u8.hash(state),
        Progress::Value(share) => {
            1u8.hash(state);
            share.to_bits().hash(state);
        }
        Progress::Error(share) => {
            2u8.hash(state);
            share.to_bits().hash(state);
        }
        Progress::Busy => 3u8.hash(state),
    }
}

fn hash_optional_f32<H: Hasher>(state: &mut H, value: Option<f32>) {
    match value {
        Some(value) => {
            true.hash(state);
            value.to_bits().hash(state);
        }
        None => false.hash(state),
    }
}

fn hash_overrides<H: Hasher>(state: &mut H, overrides: &Overrides) {
    overrides.theme.hash(state);
    overrides.font_family.hash(state);
    hash_optional_f32(state, overrides.font_size);
    overrides.font_weight.hash(state);
    overrides.font_bold_family.hash(state);
    overrides.font_bold_weight.hash(state);
}

fn hash_config_inputs<H: Hasher>(state: &mut H, config: &Config) {
    config.logo.hash(state);
    config.tab_numbers.hash(state);
    config.status_bar.hash(state);
    config.sidebar.hash(state);
    config.sidebar_side.hash(state);
    config.restore_session.hash(state);
    config.export_dir.hash(state);
    config.cursor_style.hash(state);
    config.cursor_blink.hash(state);
    config.link_key.hash(state);
    config.status.hash(state);
    config.status_style.hash(state);
    config.language.hash(state);
    config.profiles.len().hash(state);
    for profile in &config.profiles {
        profile.name.hash(state);
        profile.command.hash(state);
        match &profile.ssh {
            Some(ssh) => {
                true.hash(state);
                ssh.hash(state);
            }
            None => false.hash(state),
        }
        profile.icon.hash(state);
        profile.colour.hash(state);
        hash_overrides(state, &profile.look);
    }
    config.snippets.len().hash(state);
    for snippet in &config.snippets {
        snippet.hash(state);
    }
}

/// Fingerprints every input the shell draws from, from borrowed values, so an unchanged
/// quiet frame costs no clone and no allocation.
#[allow(clippy::too_many_arguments)]
fn frame_hash(
    size: (u32, u32),
    scale: f64,
    config: &Config,
    theme: &Theme,
    tabs: &[Tab],
    stats_generation: u64,
    progress: Progress,
    scroll: Option<usize>,
    focus: Option<egui::Rect>,
    can_copy: bool,
    message: Option<&snackbar::Message>,
    sidebar: &sidebar::Sidebar,
    rows: &[sidebar::Row<'_>],
    profile: Option<&str>,
) -> u64 {
    let mut state = DefaultHasher::new();
    size.hash(&mut state);
    scale.to_bits().hash(&mut state);
    theme.hash(&mut state);
    tabs.len().hash(&mut state);
    for tab in tabs {
        tab.title.hash(&mut state);
        tab.active.hash(&mut state);
        tab.pinned.hash(&mut state);
        tab.custom.hash(&mut state);
    }
    stats_generation.hash(&mut state);
    hash_progress(&mut state, progress);
    scroll.hash(&mut state);
    hash_optional_rect(&mut state, focus);
    rows.len().hash(&mut state);
    for row in rows {
        row.name.hash(&mut state);
        row.icon.hash(&mut state);
        row.colour.hash(&mut state);
    }
    profile.hash(&mut state);
    sidebar.hash(&mut state);
    can_copy.hash(&mut state);
    match message {
        Some(message) => {
            true.hash(&mut state);
            message.text.hash(&mut state);
            message.kind.hash(&mut state);
        }
        None => false.hash(&mut state),
    }
    hash_config_inputs(&mut state, config);
    state.finish()
}

/// True when the walkthrough scrim stops `event` before egui or the grid sees it.
/// Presses and wheel on the scrim stop; releases and events on the card or a live
/// region pass through so a drag that began in a live region still ends.
fn scrim_blocks(
    event: &WindowEvent,
    at: Option<egui::Pos2>,
    allows_input: impl Fn(egui::Pos2) -> bool,
) -> bool {
    let stops = matches!(
        event,
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            ..
        } | WindowEvent::MouseWheel { .. }
    );
    stops && at.is_some_and(|at| !allows_input(at))
}

impl Shell {
    pub fn new(
        window: &Window,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        scale: f64,
        font_family: &str,
        db: &fontdb::Database,
    ) -> Self {
        let context = egui::Context::default();
        let faces = set_font_with(&context, font_family, db);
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
            snippet_palette: snippet_palette::State::default(),
            switcher: switcher::State::default(),
            settings: settings::State::default(),
            session_notice: session_notice::State::default(),
            walkthrough: walkthrough::State::default(),
            pointer: None,
            snackbar: snackbar::Snackbar::default(),
            // The list of installed families is only needed by the settings panel's font
            // chooser. It is loaded after the first frame, so startup does not wait for
            // the font database to be walked.
            families: Vec::new(),
            faces,
            timing: std::env::var_os("TRYBIT_SHELL_TIMING").is_some(),
            frame: None,
            buffers_stale: true,
            buffers_for: None,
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
        if let WindowEvent::CursorMoved { position, .. } = event {
            let scale = window.scale_factor();
            self.pointer = Some(egui::pos2(
                (position.x / scale) as f32,
                (position.y / scale) as f32,
            ));
        }
        // A press or wheel on the walkthrough's scrim reaches no widget behind it and
        // closes neither a live popup nor the walkthrough. Releases pass through so a
        // drag that began in a live region still ends.
        let at = self.pointer.or_else(|| self.context.pointer_latest_pos());
        if self.walkthrough.is_open()
            && scrim_blocks(event, at, |at| self.walkthrough.allows_input(at))
        {
            return true;
        }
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
        stats_generation: u64,
        progress: Progress,
        scroll: Option<usize>,
        focus: Option<egui::Rect>,
        menu: &context_menu::Menu<'_>,
        sidebar: &mut sidebar::Sidebar,
        rows: &[sidebar::Row<'_>],
        profile: Option<&str>,
    ) -> Option<Chosen> {
        let started = std::time::Instant::now();
        let now = self.context.input(|input| input.time) as f32;
        let size = window.inner_size();
        let quiet =
            !self.context.has_requested_repaint() && self.state.egui_input().events.is_empty();
        let hash = frame_hash(
            (size.width, size.height),
            window.scale_factor(),
            config,
            theme,
            tabs,
            stats_generation,
            progress,
            scroll,
            focus,
            menu.can_copy,
            self.snackbar.current(now),
            sidebar,
            rows,
            profile,
        );
        if quiet && self.frame == Some(hash) {
            return None;
        }
        let message = self.snackbar.current(now).cloned();
        let remaining = self.snackbar.remaining(now);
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
            // The theme's tokens become egui's visuals first, so every standard widget
            // (buttons, fields, sliders, scroll bars) draws in the same look.
            style::apply(ctx, theme);
            // The tab bar is always drawn; the logo and tab numbers can be switched off.
            self.bar.tab_numbers = config.tab_numbers;
            if let Some(action) = title_bar::show(
                ctx,
                theme,
                tabs,
                &mut self.bar,
                config.logo,
                !config.sidebar,
                config.sidebar_side,
            ) {
                chosen = Some(Chosen::Bar(action));
            }
            // The sidebar comes before the status bar: the column runs to the window's
            // floor, and the band fills only the room to its left. Its side follows the
            // config at once, so a reload moves the rail on the next frame.
            sidebar.set_side(config.sidebar_side);
            if let Some(event) = sidebar.show(ctx, theme, rows, config.status_bar) {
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
            // The corner fillets go over the bands and the grid's corner, before the
            // floating layers.
            corners::paint(
                ctx,
                theme,
                config.sidebar_side,
                config.sidebar,
                config.status_bar,
            );
            // The panel covers the window, so the menus and the popups are drawn over
            // it, not under it. A press on the title-bar Settings button is the button's
            // own toggle, so the panel does not treat it as an outside press.
            let toggle = self.bar.settings;
            if let Some(change) = self
                .settings
                .show(ctx, theme, config, &self.families, toggle)
            {
                chosen = Some(Chosen::Settings(change));
            }
            if let Some(item) = self.menu.show(ctx, theme, menu) {
                chosen = Some(Chosen::Terminal(item));
            }
            if let Some(item) = self.profile_menu.show(ctx, theme) {
                chosen = Some(Chosen::ProfileMenu(item));
            }
            self.form.set_keyring_allowed(!self.walkthrough.is_open());
            if let Some(answer) = self.form.show(ctx, theme, &config.profiles, &self.families) {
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
            // The snippet group palette lists the snippets that run in the active profile.
            if self.snippet_palette.is_open() {
                let rows: Vec<snippet_list::Row<'_>> = config
                    .snippets
                    .iter()
                    .enumerate()
                    .filter(|(_, snippet)| {
                        snippet.pins.is_empty()
                            || profile
                                .is_some_and(|name| snippet.pins.iter().any(|pin| pin == name))
                    })
                    .map(|(index, snippet)| snippet_list::Row {
                        index,
                        name: &snippet.name,
                        text: &snippet.text,
                    })
                    .collect();
                if let Some(index) = self.snippet_palette.show(ctx, theme, &rows) {
                    chosen = Some(Chosen::SnippetRun(index));
                }
            }
            // The palette is drawn last: it sits over every other surface while it is out.
            if let Some(action) = self.palette.show(ctx, theme, config, tabs) {
                chosen = Some(Chosen::Palette(action));
            }
            // The switcher sits over the palette's place while `Ctrl+Tab` walks the tabs.
            if let Some(index) = self.switcher.show(ctx, theme, tabs) {
                chosen = Some(Chosen::Switcher(index));
            }
            // The broken session notice is drawn over every other surface,
            // including the palette and the switcher.
            if let Some(choice) = self.session_notice.show(ctx, theme) {
                chosen = Some(Chosen::Session(choice));
            }
            // The walkthrough sits over every other surface while it is out. Its live
            // regions are the rectangles the parts above recorded this frame.
            let rail = sidebar.targets();
            if self.walkthrough.is_open() {
                if self.snippets.is_open() && self.snippets.rect().is_some() {
                    self.walkthrough.note(Tag::SnippetsOpened);
                }
                if self.snippet_palette.is_open() && self.snippet_palette.rect().is_some() {
                    self.walkthrough.note(Tag::SnippetPaletteOpened);
                }
                if self.settings.on_snippets_page() && self.settings.rect().is_some() {
                    self.walkthrough.note(Tag::SettingsSnippetsOpened);
                }
            }
            let screen = ctx.screen_rect();
            let bar_rect = egui::Rect::from_min_size(
                screen.min,
                egui::vec2(screen.width(), title_bar::HEIGHT),
            );
            let settings_button = self.bar.settings;
            let settings_tile = rail
                .settings
                .or_else(|| settings_button.is_positive().then_some(settings_button));
            let mut popups = Vec::new();
            for rect in [
                self.menu.rect(),
                self.profile_menu.rect(),
                self.form.rect(),
                self.bar.menu_rect,
                self.bar.tab_menu.popup_rect(),
            ]
            .into_iter()
            .flatten()
            {
                if rect.is_positive() {
                    popups.push(rect);
                }
            }
            let targets = walkthrough::Targets {
                bar: Some(bar_rect),
                rail: rail.rail,
                terminal: Some(ctx.available_rect()),
                snippets_tile: rail.snippets,
                snippet_list: self.snippets.rect(),
                snippet_form: self.snippet_form.rect(),
                snippet_palette: self.snippet_palette.rect(),
                settings_tile,
                settings_panel: self.settings.rect(),
                popups,
            };
            if self.walkthrough.show(ctx, theme, &targets).is_some() {
                chosen = Some(Chosen::OnboardingDone);
            }
            // The snackbar sits above every surface for its few seconds, above the
            // status band when the band is shown and at the floor when it is not.
            if let Some(message) = &message {
                if let Some(remaining) = remaining {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f32(remaining));
                }
                let above = if config.status_bar {
                    status_bar::HEIGHT + space::MD
                } else {
                    space::MD
                };
                snackbar::show(ctx, theme, message, above);
            }
        });
        self.state
            .handle_platform_output(window, output.platform_output);
        self.pixels_per_point = output.pixels_per_point;
        self.jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        self.textures.append(output.textures_delta);
        self.frame = Some(hash);
        self.buffers_stale = true;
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

    /// Shows a message in the shared snackbar at the bottom center. The newest message
    /// replaces the old one.
    pub fn notify(&mut self, message: snackbar::Message) {
        let now = self.context.input(|input| input.time) as f32;
        self.snackbar.post(message, now);
        self.context.request_repaint();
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

    /// Opens the snippet group palette, or closes it when it is already out.
    pub fn toggle_snippet_palette(&mut self) {
        if self.snippet_palette.is_open() {
            self.snippet_palette.close();
        } else {
            self.snippet_palette.open();
        }
        self.context.request_repaint();
    }

    /// Opens or closes the settings panel.
    pub fn toggle_settings(&mut self) {
        self.settings.toggle();
        self.context.request_repaint();
    }

    /// Opens the walkthrough at its first step. The settings panel goes away at once,
    /// with no slide, and every popup of the previous state closes.
    pub fn open_walkthrough(&mut self) {
        self.close_transient();
        self.walkthrough.open();
        self.invalidate();
        self.context.request_repaint();
    }

    /// Closes the walkthrough and every popup of the demo state, without a slide.
    pub fn close_walkthrough(&mut self) {
        self.close_transient();
        self.walkthrough.close();
        self.invalidate();
        self.context.request_repaint();
    }

    /// True while the walkthrough is out.
    pub fn walkthrough_open(&self) -> bool {
        self.walkthrough.is_open()
    }

    /// Records a try action for the open walkthrough.
    pub fn walkthrough_note(&mut self, tag: Tag) {
        self.walkthrough.note(tag);
        self.context.request_repaint();
    }

    /// True when the current walkthrough step names the terminal as live.
    pub fn walkthrough_terminal_live(&self) -> bool {
        self.walkthrough.is_open()
            && self
                .walkthrough
                .step_has(walkthrough::model::Live::Terminal)
    }

    /// True when a point is inside a live region of the current walkthrough step, with
    /// the card's area cut out.
    pub fn walkthrough_live_at(&self, at: egui::Pos2) -> bool {
        self.walkthrough.is_open()
            && self
                .walkthrough
                .live_regions()
                .iter()
                .any(|rect| rect.contains(at))
    }

    /// True when a point can reach the terminal grid during the walkthrough: only when
    /// the terminal is live on this step and the point is not under the card or scrim.
    pub fn walkthrough_allows_terminal_at(&self, at: egui::Pos2) -> bool {
        self.walkthrough_terminal_live() && self.walkthrough_live_at(at)
    }

    /// Closes every popup and the settings panel at once, leaving the walkthrough alone.
    fn close_transient(&mut self) {
        self.menu.close();
        self.profile_menu.close();
        self.form.close();
        self.snippets.close();
        self.snippet_form.close();
        self.palette.close();
        self.snippet_palette.close();
        self.switcher.close();
        self.settings.close_now();
        self.bar.close_menu();
    }

    /// Fills the settings panel's font list. Called after the first frame, so startup
    /// draws the window before the font database is walked.
    pub fn load_families(&mut self, db: &fontdb::Database) {
        self.families = crate::font::families_in(db);
        self.invalidate();
    }

    /// Opens the startup notice for a session file that could not be restored.
    pub fn open_session_notice(&mut self, detail: impl Into<String>) {
        self.session_notice.open(detail);
        self.invalidate();
        self.context.request_repaint();
    }

    /// True while a menu or popup is open, so Escape is caught by the shell.
    pub fn menu_open(&self) -> bool {
        self.menu.is_open()
            || self.profile_menu.is_open()
            || self.form.is_open()
            || self.snippets.is_open()
            || self.snippet_form.is_open()
            || self.palette.is_open()
            || self.snippet_palette.is_open()
            || self.bar.menu_open()
            || self.session_notice.is_open()
    }

    /// True while the settings panel is out, or coming out: it takes Escape.
    pub fn settings_open(&self) -> bool {
        self.settings.is_open()
    }

    /// True while the broken-session notice waits for one of its buttons.
    pub fn notice_open(&self) -> bool {
        self.session_notice.is_open()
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

    /// The profiles the snippet in the popup is pinned to.
    pub fn snippet_pins(&self) -> Vec<String> {
        self.snippet_form.pins()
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
            || self.snippet_palette.is_open()
            || self.session_notice.is_open()
            || self.bar.renaming()
            || self.context.wants_keyboard_input()
    }

    /// Handles Escape: the settings search clears first, and a second press closes the
    /// panel and every menu or popup.
    pub fn escape(&mut self) {
        // The same Escape may have reached egui before this call; drop it there so the
        // panel does not act on one press twice.
        self.state.egui_input_mut().events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                }
            )
        });
        if self.settings.clear_search() {
            self.context.request_repaint();
            return;
        }
        self.close_menu();
    }

    /// Closes every menu, popup and the settings panel, as Escape does. The broken-session
    /// notice stays open until one of its buttons is pressed.
    pub fn close_menu(&mut self) {
        self.menu.close();
        self.profile_menu.close();
        self.form.close();
        self.snippets.close();
        self.snippet_form.close();
        self.palette.close();
        self.snippet_palette.close();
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
        self.invalidate();
    }

    /// Says whether the desktop has a window menu of its own, which a right press on the
    /// bar asks for instead of drawing ours.
    pub fn set_system_menu(&mut self, on: bool) {
        self.bar.system_menu = on;
        self.invalidate();
    }

    /// Rasterises the shell's text again in another family, after a config change.
    pub fn set_font(&mut self, font_family: &str) {
        let db = crate::font::database();
        self.faces = set_font_with(&self.context, font_family, &db);
        self.families = crate::font::families_in(&db);
        self.invalidate();
    }

    /// True when egui asked for another frame: an animation, or a hover that moved.
    pub fn wants_repaint(&self) -> bool {
        self.context.has_requested_repaint()
    }

    /// Forces the next frame to build the shell again, for a change the frame key
    /// cannot see, such as new faces in the egui context.
    pub fn invalidate(&mut self) {
        self.frame = None;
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
        let descriptor = (screen.size_in_pixels, screen.pixels_per_point);
        if self.buffers_stale || self.buffers_for != Some(descriptor) {
            self.renderer
                .update_buffers(device, queue, encoder, &self.jobs, &screen);
            self.buffers_stale = false;
            self.buffers_for = Some(descriptor);
        }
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
    let db = crate::font::database();
    set_font_with(&context, font_family, &db);
    context
}

/// The terminal's own face, found the same way the atlas finds it: the family the config
/// names, else the system's monospace face, with its name so the log can say which.
fn face(db: &fontdb::Database, family: &str) -> Option<(String, Vec<u8>)> {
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
        .then(|| crate::font::bundled_face(db))
        .flatten()
        .or_else(|| db.query(&query))
        .or_else(|| db.faces().next().map(|face| face.id))?;
    named_face(db, id)
}

/// The desktop's own UI face, so the bar's words look like the rest of the desktop rather
/// than like the terminal. The families a desktop most often has are asked by name first,
/// in a fixed order, so a new fontconfig alias cannot change the bar's face under us; the
/// generic sans family is the fallback for a machine with none of them.
fn ui_face(db: &fontdb::Database) -> Option<(String, Vec<u8>)> {
    const NAMED: [&str; 4] = ["Noto Sans", "DejaVu Sans", "Liberation Sans", "Cantarell"];
    let generic = [fontdb::Family::SansSerif];
    let named: Vec<fontdb::Family> = NAMED
        .iter()
        .map(|name| fontdb::Family::Name(name))
        .collect();
    for families in [&named[..], &generic[..]] {
        let query = fontdb::Query {
            families,
            weight: fontdb::Weight::NORMAL,
            stretch: fontdb::Stretch::Normal,
            style: fontdb::Style::Normal,
        };
        if let Some(found) = db.query(&query).and_then(|id| named_face(db, id)) {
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

/// Gives egui the UI families and the terminal's own face: bundled Roboto (regular and
/// medium) for the bar's words, the desktop's face as the fallback for a glyph Roboto
/// lacks, and the terminal's for anything that must line up with the grid. Without this
/// the shell has no font at all, because egui's own fonts are switched off (ADR 0008,
/// ADR 0011).
fn set_font_with(context: &egui::Context, family: &str, db: &fontdb::Database) -> (String, String) {
    let (terminal_name, terminal_font) =
        if crate::font::is_bundled(family) && crate::font::bundled_face(db).is_some() {
            (
                crate::font::BUNDLED_FAMILY.to_string(),
                std::sync::Arc::new(egui::FontData::from_static(crate::font::BUNDLED)),
            )
        } else {
            let Some((name, bytes)) = face(db, family) else {
                eprintln!("config: no font face for the shell, its text stays off");
                return (String::new(), String::new());
            };
            (name, std::sync::Arc::new(egui::FontData::from_owned(bytes)))
        };
    let mut fonts = egui::FontDefinitions::empty();
    fonts.font_data.insert("terminal".to_owned(), terminal_font);
    fonts.font_data.insert(
        "roboto-regular".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(crate::font::ROBOTO_REGULAR)),
    );
    fonts.font_data.insert(
        "roboto-medium".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(crate::font::ROBOTO_MEDIUM)),
    );
    let fallback = ui_face(db).map(|(name, bytes)| {
        fonts.font_data.insert(
            "ui-fallback".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        name
    });
    let mut proportional = vec!["roboto-regular".to_owned()];
    let mut medium = vec!["roboto-medium".to_owned()];
    if fallback.is_some() {
        proportional.push("ui-fallback".to_owned());
        medium.push("ui-fallback".to_owned());
    }
    proportional.push("terminal".to_owned());
    medium.push("terminal".to_owned());
    let medium_family = std::sync::Arc::from(super::material::type_scale::MEDIUM_FAMILY);
    fonts
        .families
        .insert(egui::FontFamily::Proportional, proportional);
    fonts
        .families
        .insert(egui::FontFamily::Name(medium_family), medium);
    fonts
        .families
        .insert(egui::FontFamily::Monospace, vec!["terminal".to_owned()]);
    context.set_fonts(fonts);
    (crate::font::ROBOTO_FAMILY.to_string(), terminal_name)
}

fn colour(colour: crate::colour::Colour) -> egui::Color32 {
    egui::Color32::from_rgb(colour.r, colour.g, colour.b)
}

#[cfg(test)]
mod tests {
    use super::scrim_blocks;
    use egui::pos2;
    use winit::event::{
        DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
    };

    fn mouse(state: ElementState) -> WindowEvent {
        WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state,
            button: MouseButton::Left,
        }
    }

    fn wheel() -> WindowEvent {
        WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(),
            delta: MouseScrollDelta::LineDelta(0.0, 1.0),
            phase: TouchPhase::Moved,
        }
    }

    #[test]
    fn the_frame_hash_changes_when_any_input_changes() {
        use super::frame_hash;
        use crate::config::{Config, Overrides, Profile, Snippet};
        use crate::emulator::Progress;
        use crate::ui::controls::snackbar;
        use crate::ui::icons::Icon;
        use crate::ui::sidebar;
        use crate::ui::title_bar::Tab;

        let config = Config::default();
        let theme = crate::theme::Theme::default();
        let tabs = vec![Tab {
            title: "shell".to_string(),
            active: true,
            pinned: false,
            custom: false,
        }];
        let sidebar = sidebar::Sidebar::with_visible(true);
        let rows: Vec<sidebar::Row<'_>> = Vec::new();
        let hash = |config: &Config,
                    theme: &crate::theme::Theme,
                    tabs: &[Tab],
                    stats: u64,
                    sidebar: &sidebar::Sidebar,
                    message: Option<&snackbar::Message>,
                    rows: &[sidebar::Row<'_>],
                    profile: Option<&str>| {
            frame_hash(
                (800, 600),
                1.0,
                config,
                theme,
                tabs,
                stats,
                Progress::None,
                None,
                None,
                false,
                message,
                sidebar,
                rows,
                profile,
            )
        };
        let base = hash(&config, &theme, &tabs, 0, &sidebar, None, &rows, None);

        let mut changed_theme = theme.clone();
        changed_theme.ui.accent.r ^= 1;
        assert_ne!(
            base,
            hash(
                &config,
                &changed_theme,
                &tabs,
                0,
                &sidebar,
                None,
                &rows,
                None
            )
        );
        assert_ne!(
            base,
            hash(&config, &theme, &tabs, 1, &sidebar, None, &rows, None)
        );
        let mut changed_tabs = tabs.clone();
        changed_tabs[0].title.push('!');
        assert_ne!(
            base,
            hash(
                &config,
                &theme,
                &changed_tabs,
                0,
                &sidebar,
                None,
                &rows,
                None
            )
        );

        let mut with_profile = config.clone();
        with_profile.profiles.push(Profile {
            name: "work".to_string(),
            command: "sh".to_string(),
            ssh: None,
            icon: String::new(),
            colour: None,
            look: Overrides::default(),
        });
        assert_ne!(
            base,
            hash(&with_profile, &theme, &tabs, 0, &sidebar, None, &rows, None)
        );
        let mut with_snippet = config.clone();
        with_snippet.snippets.push(Snippet {
            name: "list".to_string(),
            text: "ls".to_string(),
            pins: Vec::new(),
            key: None,
        });
        assert_ne!(
            base,
            hash(&with_snippet, &theme, &tabs, 0, &sidebar, None, &rows, None)
        );

        let mut toggled = sidebar.clone();
        toggled.toggle();
        assert_ne!(
            base,
            hash(&config, &theme, &tabs, 0, &toggled, None, &rows, None)
        );
        let row = sidebar::Row {
            name: "work",
            icon: Icon::FALLBACK,
            colour: crate::colour::Colour::BLACK,
        };
        assert_ne!(
            base,
            hash(&config, &theme, &tabs, 0, &sidebar, None, &[row], None)
        );
        assert_ne!(
            base,
            hash(
                &config,
                &theme,
                &tabs,
                0,
                &sidebar,
                None,
                &rows,
                Some("work")
            )
        );

        let info = snackbar::Message::info("saved");
        let error = snackbar::Message::error("saved");
        let with_info = hash(
            &config,
            &theme,
            &tabs,
            0,
            &sidebar,
            Some(&info),
            &rows,
            None,
        );
        assert_ne!(base, with_info);
        assert_ne!(
            with_info,
            hash(
                &config,
                &theme,
                &tabs,
                0,
                &sidebar,
                Some(&error),
                &rows,
                None
            )
        );

        let mut changed_config = config.clone();
        changed_config.status_bar = !changed_config.status_bar;
        assert_ne!(
            base,
            hash(
                &changed_config,
                &theme,
                &tabs,
                0,
                &sidebar,
                None,
                &rows,
                None
            )
        );
    }

    #[test]
    fn the_scrim_stops_presses_and_wheel_but_not_releases() {
        let scrim = pos2(10.0, 10.0);
        let live = pos2(500.0, 300.0);
        let allows = |at: egui::Pos2| at == live;
        assert!(scrim_blocks(
            &mouse(ElementState::Pressed),
            Some(scrim),
            allows
        ));
        assert!(
            !scrim_blocks(&mouse(ElementState::Released), Some(scrim), allows),
            "a release on the scrim reaches the grid so a drag ends"
        );
        assert!(scrim_blocks(&wheel(), Some(scrim), allows));
        assert!(!scrim_blocks(
            &mouse(ElementState::Pressed),
            Some(live),
            allows
        ));
        assert!(!scrim_blocks(&mouse(ElementState::Pressed), None, allows));
    }
}
