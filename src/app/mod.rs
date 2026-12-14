//! The event loop: one window, the tabs and splits in it, and the sessions behind
//! them.
//!
//! The window draws one cell grid. `compose` builds that grid from the tab bar and
//! the panes, so the renderer needs to know nothing about tabs, splits or ptys.

pub mod chrome;
pub mod compose;
pub mod latency;
pub mod present;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

use crate::config::{self, Config};
use crate::emulator::Progress;
use crate::emulator::{Cell, Geometry, Key, Mods, Policy};
use crate::mux::{Axis, Close, Direction, Mux, PaneId, Rect};
use crate::pty::CellSize;
use crate::render::Renderer;
use crate::session::Session;
use crate::stats::{self, Sampler};
use crate::ui::layout;
use crate::ui::shell::Shell;
use crate::ui::title_bar::{Action as BarAction, Tab};
use compose::{compose, pane_area, PaneView};
use latency::{monotonic_ns, Latency};
use present::Present;

/// Why the event loop was woken: a pane has output, or the config file changed.
enum Wake {
    Output,
    Config,
}

/// Starts the window and runs until it closes.
pub fn run() -> Result<(), String> {
    let event_loop = EventLoop::<Wake>::with_user_event()
        .build()
        .map_err(|err| format!("cannot start the event loop: {err}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let mut app = App::new(proxy);
    event_loop
        .run_app(&mut app)
        .map_err(|err| format!("the event loop failed: {err}"))
}

struct App {
    proxy: EventLoopProxy<Wake>,
    config: Config,
    config_path: Option<PathBuf>,
    /// Kept alive for the life of the app; dropping it stops the watcher. It is
    /// replaced when the config starts naming other files.
    watch: Option<config::watch::Running>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    mux: Option<Mux>,
    sessions: HashMap<PaneId, Session>,
    cell: CellSize,
    grid: (u16, u16),
    /// The window's scale factor: the config's font size is in logical points, and
    /// the atlas is rasterised at `font_size * scale` physical pixels.
    scale: f64,
    /// The egui shell: the title bar now, the sidebar and the panels next. Held out of
    /// the renderer while a frame is drawn, so both can borrow it.
    ui: Option<Shell>,
    /// What the bar answered last frame. It is acted on with the event loop in hand.
    pending: Option<BarAction>,
    /// The machine's own numbers for the status bar, read at most once a second.
    sampler: Sampler,
    /// `user@host`, the name a tab carries when its pane has none.
    name: String,
    mods: ModifiersState,
    /// Where the pointer was, in physical pixels, and which edge it is on. The window has
    /// no frame, so the program answers for the edges itself.
    pointer: (f64, f64),
    edge: Option<chrome::Edge>,
    /// `TRYBIT_FRAME_TIMING`: print what one frame costs. Off by default.
    frame_timing: bool,
    /// `TRYBIT_RESIZE_LOG`: print every resize the window hears, and the frame it drew,
    /// with the size the window had at that moment. It is how a slow resize is told apart
    /// from a slow frame.
    resize_log: bool,
    /// When the last resize arrived, so the log can say how far apart they are.
    resized_at: Option<std::time::Instant>,
    shell: String,
    latency: Latency,
    /// Presentation feedback, present only when the latency probe is on.
    present: Option<Present>,
}

impl App {
    fn new(proxy: EventLoopProxy<Wake>) -> Self {
        let config_path = Config::path();
        let (config, message) = match &config_path {
            Some(path) => Config::load_or_first_run(path),
            None => (
                Config::default(),
                Some("no config directory: using the defaults".to_string()),
            ),
        };
        if let Some(message) = message {
            eprintln!("config: {message}");
        }
        let disk_mounts = config.disk_mounts.clone();
        let watch = config_path
            .as_ref()
            .map(|path| watch_files(config::watch_paths(path, &config), proxy.clone()));
        Self {
            proxy,
            config,
            config_path,
            watch,
            window: None,
            renderer: None,
            mux: None,
            sessions: HashMap::new(),
            cell: CellSize {
                width: 9,
                height: 20,
            },
            grid: (80, 24),
            scale: 1.0,
            ui: None,
            pending: None,
            sampler: {
                let mut sampler = Sampler::new();
                sampler.set_mounts(disk_mounts.clone());
                sampler
            },
            name: stats::user_at_host(),
            mods: ModifiersState::empty(),
            pointer: (0.0, 0.0),
            edge: None,
            frame_timing: std::env::var_os("TRYBIT_FRAME_TIMING").is_some(),
            resize_log: std::env::var_os("TRYBIT_RESIZE_LOG").is_some(),
            resized_at: None,
            shell: std::env::var("SHELL").unwrap_or_else(|_| "sh".to_string()),
            latency: Latency::from_env(),
            present: None,
        }
    }

    fn pane_area(&self) -> Rect {
        pane_area(self.grid)
    }

    /// The bar's height in physical pixels. Zero when the bar is switched off, and then
    /// the terminal gets the whole window.
    fn bar_px(&self) -> u32 {
        layout::bar_height(self.scale, self.config.tab_bar)
    }

    /// The status bar's height in physical pixels. Zero when it is switched off.
    fn status_px(&self) -> u32 {
        layout::status_height(self.scale, self.config.status_bar)
    }

    /// The empty border the grid keeps from every edge of the window, in pixels.
    fn margin_px(&self) -> u32 {
        (f64::from(self.config.margin) * self.scale).round() as u32
    }

    /// The cell grid a window of `size` holds between the two bars and the margin.
    fn grid_for(&self, size: winit::dpi::PhysicalSize<u32>) -> (u16, u16) {
        layout::grid_for(
            (size.width, size.height),
            (u32::from(self.cell.width), u32::from(self.cell.height)),
            self.bar_px(),
            self.status_px(),
            self.margin_px(),
        )
    }

    /// The tabs as the bar shows them: a title, and whether it is the active one.
    fn tabs(&self) -> Vec<Tab> {
        let Some(mux) = &self.mux else {
            return Vec::new();
        };
        mux.tabs()
            .iter()
            .enumerate()
            .map(|(index, tab)| Tab {
                // A pane that set its own title keeps it; otherwise the tab says where
                // this session is, as `user@host`.
                title: self
                    .sessions
                    .get(&tab.focus)
                    .map(|session| session.title())
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| self.name.clone()),
                active: index == mux.active(),
            })
            .collect()
    }

    fn geometry(&self, rect: Rect) -> Geometry {
        Geometry::with_cell(
            rect.height as usize,
            rect.width as usize,
            self.cell.width as usize,
            self.cell.height as usize,
        )
    }

    /// Starts a session for `pane` at `rect`.
    fn start_session(&mut self, pane: PaneId, rect: Rect) -> Result<(), String> {
        let proxy = self.proxy.clone();
        let policy = Policy {
            scrollback: self.config.scrollback,
        };
        let mut session = Session::spawn(
            &self.shell,
            &[],
            self.geometry(rect),
            self.cell,
            policy,
            move || {
                let _ = proxy.send_event(Wake::Output);
            },
        )?;
        session.set_theme(&self.config.theme);
        self.sessions.insert(pane, session);
        Ok(())
    }

    /// Gives every pane the size of its rectangle, so each pty has its own size.
    fn relayout(&mut self) {
        let Some(mux) = &self.mux else {
            return;
        };
        let rects = mux.active_tab().rects(self.pane_area());
        for (pane, rect) in rects {
            let geometry = self.geometry(rect);
            if let Some(session) = self.sessions.get_mut(&pane) {
                if let Err(message) = session.resize(geometry) {
                    eprintln!("pane {pane}: {message}");
                }
            }
        }
        self.redraw();
    }

    /// Adds a tab and starts its session.
    fn new_tab(&mut self) {
        let Some(mux) = &mut self.mux else {
            return;
        };
        let pane = mux.next_pane();
        mux.new_tab(pane);
        let rect = self.pane_area();
        if let Err(message) = self.start_session(pane, rect) {
            eprintln!("{message}");
        }
        self.relayout();
    }

    /// Splits the focused pane and starts a session in the new one.
    fn split(&mut self, axis: Axis) {
        let Some(mux) = &mut self.mux else {
            return;
        };
        let pane = mux.next_pane();
        if let Err(message) = mux.split(pane, axis) {
            eprintln!("{message}");
            return;
        }
        let rect = self.pane_area();
        if let Err(message) = self.start_session(pane, rect) {
            eprintln!("{message}");
        }
        self.relayout();
    }

    /// Closes the focused pane, or the window when it was the last one.
    fn close_pane(&mut self, event_loop: &ActiveEventLoop) {
        let Some(mux) = &mut self.mux else {
            return;
        };
        match mux.close_focused() {
            Close::Window => event_loop.exit(),
            Close::Tab(_) => self.relayout(),
            Close::Pane(pane) => {
                if let Some(mut session) = self.sessions.remove(&pane) {
                    session.close();
                }
                self.relayout();
            }
        }
    }

    /// Reads the config and the theme again. A file that does not parse leaves the
    /// last good settings in force; the window never stops for a typo.
    fn reload(&mut self) {
        let Some(path) = self.config_path.clone() else {
            return;
        };
        match Config::load(&path) {
            Ok(config) => {
                let old = self.config.clone();
                let font_changed = config.font_size != old.font_size
                    || config.fonts() != old.fonts()
                    || config.margin != old.margin;
                eprintln!("config: reloaded {}", path.display());
                self.config = config;
                self.sampler.set_mounts(self.config.disk_mounts.clone());
                // A font that does not build stays out of the config, so the file and the
                // window never disagree about the font that is on screen.
                if font_changed && !self.apply_font() {
                    self.config = self.config.clone().keep_font_of(&old);
                }
                self.retarget_watch();
                if let Some(renderer) = self.renderer.as_mut() {
                    // The leftover strip below the last whole row takes the terminal's own
                    // background, so the window ends where the grid ends.
                    renderer.set_background(self.config.theme.terminal.background);
                }
                for session in self.sessions.values_mut() {
                    session.set_theme(&self.config.theme);
                }
                self.relayout();
                self.redraw();
            }
            Err(message) => {
                eprintln!("config: {message}; keeping the last good settings");
            }
        }
    }

    /// Keeps the watcher on the files the current config names. A reload that switches
    /// the theme from a built-in name to a file must start watching that file, or the
    /// edits to it would never be seen.
    fn retarget_watch(&mut self) {
        let Some(path) = self.config_path.clone() else {
            return;
        };
        let paths = config::watch_paths(&path, &self.config);
        if self
            .watch
            .as_ref()
            .is_some_and(|watch| watch.covers(&paths))
        {
            return;
        }
        self.watch = Some(watch_files(paths, self.proxy.clone()));
    }

    /// Rasterises the configured font again and takes the new cell size and grid.
    /// The window, the device and the surface stay. A font that does not build
    /// leaves the old one in place, exactly as at start, and answers false.
    fn apply_font(&mut self) -> bool {
        let Some(renderer) = self.renderer.as_mut() else {
            return false;
        };
        let size = font_pixels(self.config.font_size, self.scale);
        let fonts = self.config.fonts();
        let (width, height) = match renderer.set_font(size, &fonts) {
            Ok(cell) => cell,
            Err(message) => {
                eprintln!("config: {message}; keeping the old font");
                return false;
            }
        };
        // The name in the config is a wish; this is the face on the screen.
        let face = renderer.font_name().to_string();
        let bold_face = renderer.bold_face().map(str::to_string);
        self.cell = CellSize {
            width: width as u16,
            height: height as u16,
        };
        // The bar keeps its own face; only the grid's family changes.
        if let Some(shell) = &mut self.ui {
            shell.set_font(&self.config.font_family);
            let (bar_face, grid_face) = shell.faces();
            eprintln!("config: the bar draws '{bar_face}', the grid draws '{grid_face}'");
        }
        if let Some(size) = self.window.as_ref().map(|window| window.inner_size()) {
            self.grid = self.grid_for(size);
        }
        // The cut on the screen, and the one bold text gets: a weight setting that found
        // no bold face is the difference between a real bold and a doubled shape.
        match &bold_face {
            Some(bold) => eprintln!("config: bold text draws '{bold}'"),
            None => eprintln!("config: '{face}' has no bold cut, so bold text is drawn twice"),
        }
        eprintln!(
            "config: font {} at {} gave a {}x{} cell, grid {}x{}",
            if self.config.font_family.is_empty() {
                "the default monospace"
            } else {
                &self.config.font_family
            },
            size,
            self.cell.width,
            self.cell.height,
            self.grid.0,
            self.grid.1
        );
        // Saying so once is the difference between "the font did not apply" and "that
        // family is not installed".
        if !self.config.font_family.trim().is_empty()
            && !same_family(&face, &self.config.font_family)
        {
            eprintln!(
                "config: the family '{}' is not installed, so '{face}' is drawn instead",
                self.config.font_family
            );
        }
        true
    }

    /// Builds the cell grid the window draws.
    fn compose(&self) -> Vec<Vec<Cell>> {
        let Some(mux) = &self.mux else {
            return Vec::new();
        };
        compose(mux, self.grid, &self.config.theme, |pane| {
            self.sessions.get(&pane).map(|session| PaneView {
                cells: session.cells(),
                cursor: session.cursor_cell(),
                title: session.title(),
            })
        })
    }

    /// Sends a key to the focused pane, or runs a shortcut.
    fn on_key(&mut self, event_loop: &ActiveEventLoop, event: &KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        let ctrl = self.mods.control_key();
        let shift = self.mods.shift_key();
        let alt = self.mods.alt_key();
        if ctrl && shift {
            match event.logical_key {
                WinitKey::Character(ref text) => match text.to_lowercase().as_str() {
                    "t" => return self.new_tab(),
                    "w" => return self.close_pane(event_loop),
                    "d" => return self.split(Axis::Horizontal),
                    "e" => return self.split(Axis::Vertical),
                    _ => {}
                },
                WinitKey::Named(NamedKey::ArrowLeft) => return self.resize(-0.05),
                WinitKey::Named(NamedKey::ArrowRight) => return self.resize(0.05),
                _ => {}
            }
        }
        if ctrl && !shift {
            if let WinitKey::Named(NamedKey::Tab) = event.logical_key {
                if let Some(mux) = &mut self.mux {
                    mux.next_tab();
                }
                self.relayout();
                return;
            }
        }
        if alt {
            let direction = match event.logical_key {
                WinitKey::Named(NamedKey::ArrowLeft) => Some(Direction::Left),
                WinitKey::Named(NamedKey::ArrowRight) => Some(Direction::Right),
                WinitKey::Named(NamedKey::ArrowUp) => Some(Direction::Up),
                WinitKey::Named(NamedKey::ArrowDown) => Some(Direction::Down),
                _ => None,
            };
            if let Some(direction) = direction {
                let area = self.pane_area();
                if let Some(mux) = &mut self.mux {
                    mux.focus_direction(direction, area);
                }
                self.redraw();
                return;
            }
        }
        let Some(key) = translate(&event.logical_key) else {
            return;
        };
        let mods = Mods { ctrl, alt, shift };
        let focus = self.mux.as_ref().map(Mux::focused);
        if let Some(pane) = focus {
            let mut sent = false;
            if let Some(session) = self.sessions.get_mut(&pane) {
                match session.key(key, mods) {
                    Ok(()) => sent = true,
                    Err(message) => eprintln!("pane {pane}: {message}"),
                }
            }
            if sent {
                self.latency.on_key();
            }
        }
    }

    fn resize(&mut self, delta: f32) {
        if let Some(mux) = &mut self.mux {
            if mux.resize_focused(delta) {
                self.relayout();
            }
        }
    }

    /// Does what the bar answered on the last frame. It needs the event loop, which the
    /// frame itself does not have.
    fn handle_bar(&mut self, event_loop: &ActiveEventLoop) {
        let Some(action) = self.pending.take() else {
            return;
        };
        match action {
            BarAction::FocusTab(index) => {
                let changed = self.mux.as_mut().is_some_and(|mux| mux.select_tab(index));
                if changed {
                    self.relayout();
                }
            }
            BarAction::CloseTab(index) => self.close_tab(event_loop, index),
            BarAction::NewTab => self.new_tab(),
            // The window has no frame, so the bar hands the desktop the move itself, and
            // the desktop does the rest.
            BarAction::MoveWindow => {
                if let Some(window) = &self.window {
                    let _ = window.drag_window();
                }
            }
            // The desktop knows its window menu and every action in it, so it is asked
            // for at the point of the bar the press was on.
            BarAction::ShowMenu { x, y } => {
                if let Some(window) = &self.window {
                    let at = winit::dpi::PhysicalPosition::new(
                        (f64::from(x) * self.scale).round() as i32,
                        (f64::from(y) * self.scale).round() as i32,
                    );
                    window.show_window_menu(at);
                }
            }
            BarAction::Minimize => {
                if let Some(window) = &self.window {
                    window.set_minimized(true);
                }
            }
            BarAction::Maximize => {
                if let Some(window) = &self.window {
                    window.set_maximized(!window.is_maximized());
                }
            }
            BarAction::CloseWindow => event_loop.exit(),
        }
    }

    /// Closes a tab and every pane in it. The window closes with the last pane of the
    /// last tab, the same as a closed pane does.
    fn close_tab(&mut self, event_loop: &ActiveEventLoop, index: usize) {
        // The bar keeps the tabs' width for a moment, so a hand that is closing several
        // does not lose the cross it aimed at.
        if let Some(shell) = &mut self.ui {
            shell.note_closed();
        }
        let Some(panes) = self
            .mux
            .as_ref()
            .and_then(|mux| mux.tabs().get(index))
            .map(|tab| tab.panes())
        else {
            return;
        };
        for pane in panes {
            if let Some(mut session) = self.sessions.remove(&pane) {
                session.close();
            }
            let Some(outcome) = self.mux.as_mut().and_then(|mux| mux.close_pane(pane)) else {
                continue;
            };
            if outcome == Close::Window {
                event_loop.exit();
                return;
            }
        }
        self.relayout();
    }

    /// Takes the new scale: the font is rasterised again at the new size and the grid
    /// is recomputed, so text keeps its logical size when the window moves to a display
    /// with another scale.
    fn on_scale_changed(&mut self, scale: f64) {
        if (scale - self.scale).abs() < f64::EPSILON {
            return;
        }
        eprintln!("config: scale {scale} from {}", self.scale);
        self.scale = scale;
        self.apply_font();
        if let Some(window) = &self.window {
            let size = window.inner_size();
            self.on_resized(size.width, size.height);
        }
        self.relayout();
    }

    /// Remembers where the pointer is and puts the resize cursor on an edge. Called for
    /// every move, so the cursor follows the strips exactly.
    fn on_pointer(&mut self, x: f64, y: f64) {
        self.pointer = (x, y);
        let Some(window) = &self.window else {
            return;
        };
        let size = window.inner_size();
        // The bar's buttons keep their own presses, so their corner is not an edge.
        let edge =
            chrome::edge_at(self.pointer, (size.width, size.height), self.scale).filter(|_| {
                !chrome::over_controls(self.pointer, (size.width, size.height), self.scale)
            });
        if edge == self.edge {
            return;
        }
        self.edge = edge;
        let cursor = edge.map_or(winit::window::CursorIcon::Default, chrome::Edge::cursor);
        window.set_cursor(cursor);
    }

    /// Recomputes the grid from the window size and resizes every pane.
    fn on_resized(&mut self, width: u32, height: u32) {
        if let Some(renderer) = &mut self.renderer {
            renderer.resize(width, height);
        }
        if self.resize_log {
            let gap = self
                .resized_at
                .map(|at| at.elapsed().as_secs_f64() * 1e3)
                .unwrap_or(0.0);
            self.resized_at = Some(std::time::Instant::now());
            eprintln!("resize: {width}x{height} {gap:.1} ms after the last");
        }
        let grid = self.grid_for(winit::dpi::PhysicalSize::new(width, height));
        if grid != self.grid {
            self.grid = grid;
            self.relayout();
        }
        // Every size needs a frame of its own, even when the grid did not change: the two
        // bands are drawn to the window's own size, so a window that does not draw on
        // every resize is a window that stays behind the pointer.
        self.redraw();
    }

    /// Asks for one frame. The loop waits when nothing changes, so every path that
    /// changes the picture calls this.
    fn redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn draw(&mut self) {
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };
        let started = std::time::Instant::now();
        // The shell runs first: this frame's bar is decided before the frame is recorded,
        // and the click it answers is acted on once the frame is out.
        let mut shell = self.ui.take();
        if let (Some(shell), Some(window)) = (shell.as_mut(), self.window.as_ref()) {
            let stats = self.sampler.stats().clone();
            let progress = self
                .mux
                .as_ref()
                .and_then(|mux| self.sessions.get(&mux.focused()))
                .map(Session::progress)
                .unwrap_or(Progress::None);
            if let Some(action) = shell.run(
                window,
                &self.config.theme,
                &self.tabs(),
                &stats,
                progress,
                &self.config.status,
            ) {
                self.pending = Some(action);
            }
        }
        let screen = self.compose();
        let bar = self.bar_px();
        let status = self.status_px();
        // The feedback request has to leave before the commit does, so it goes first.
        if let Some(present) = &mut self.present {
            present.request();
        }
        // Tell the desk a frame is on its way. On Wayland this asks for a frame callback,
        // and winit paces the next redraw to it: one frame per refresh, at the newest size,
        // instead of a frame for every size the pointer passed through.
        if let Some(window) = &self.window {
            window.pre_present_notify();
        }
        let margin = self.margin_px();
        let rendered = {
            let latency = &mut self.latency;
            let mut drawn = || latency.on_drawn();
            renderer.render_marked(&screen, bar, status, margin, shell.as_mut(), &mut drawn)
        };
        let present_at = std::time::Instant::now();
        let present_ns = monotonic_ns();
        // One refresh at 60 Hz is up to 17 ms away; the wait is part of the
        // measurement run only and costs nothing when the probe is off.
        let presented = self
            .present
            .as_mut()
            .and_then(|present| present.wait(std::time::Duration::from_millis(20)));
        // How long the desk took to show the frame, which is the number a slow resize is
        // made of: our own work is the part before the commit.
        let shown =
            presented.map(|ns| std::time::Duration::from_nanos(ns.saturating_sub(present_ns)));
        match rendered {
            Ok(_) => self.latency.on_present(present_at, presented),
            Err(message) => eprintln!("{message}"),
        }
        // `TRYBIT_FRAME_TIMING`: what one frame costs from the first shape to the
        // present. Off by default, and it only prints, so the frame it measures is the
        // frame the window draws.
        if self.frame_timing || self.resize_log {
            // The window's size and the surface's size side by side: a frame drawn at an
            // older size than the window has is a frame that will be stretched.
            let (drawn_width, drawn_height) = renderer.size();
            let window = self
                .window
                .as_ref()
                .map(|window| window.inner_size())
                .unwrap_or_default();
            let age = self
                .resized_at
                .map(|at| started.saturating_duration_since(at).as_secs_f64() * 1e3);
            let shown = shown
                .map(|delay| format!("{:.1}", delay.as_secs_f64() * 1e3))
                .unwrap_or_else(|| "unknown".to_string());
            eprintln!(
                "frame: window {}x{}, surface {drawn_width}x{drawn_height}, {:.2} ms, resize age {}, shown {shown} ms",
                window.width,
                window.height,
                started.elapsed().as_secs_f64() * 1e3,
                age.map(|age| format!("{age:.1} ms"))
                    .unwrap_or_else(|| "none".to_string())
            );
        }
        // A screen of new text is drawn over several frames, so the characters the atlas
        // did not reach this time get another frame straight away.
        let more = renderer.pending();
        self.renderer = Some(renderer);
        // A bar that is animating, or a hover that moved, asks for the next frame.
        let animating = shell.as_ref().is_some_and(|shell| shell.wants_repaint());
        self.ui = shell;
        if more || animating {
            if self.frame_timing || self.resize_log {
                eprintln!("again: atlas {more}, bar {animating}");
            }
            self.redraw();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // The surface must be dropped before the window it was created from, or the
        // process segfaults on the way out. Sessions close their children here too.
        self.renderer = None;
        self.window = None;
        for session in self.sessions.values_mut() {
            session.close();
        }
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // The window's bar is the one this program draws, so the desktop's is off. The
        // desktop still moves the window with its own modifier, and resizes it from the
        // edges on a compositor that offers that to a frameless window.
        let attributes = Window::default_attributes()
            .with_title("TryBit Terminal")
            .with_decorations(false)
            .with_inner_size(winit::dpi::LogicalSize::new(960, 640));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                eprintln!("cannot create a window: {err}");
                event_loop.exit();
                return;
            }
        };
        self.scale = window.scale_factor();
        let renderer = match Renderer::new(
            window.clone(),
            wgpu::Backends::all(),
            self.config.theme.terminal.background,
            font_pixels(self.config.font_size, self.scale),
            &self.config.fonts(),
        ) {
            Ok(renderer) => renderer,
            Err(message) => {
                eprintln!("{message}");
                event_loop.exit();
                return;
            }
        };
        let (cell_w, cell_h) = renderer.cell_size();
        self.cell = CellSize {
            width: cell_w as u16,
            height: cell_h as u16,
        };
        self.grid = self.grid_for(window.inner_size());
        eprintln!(
            "config: scale {}, font {} px ({} x {}) gave a {cell_w}x{cell_h} cell, grid {}x{}",
            self.scale,
            font_pixels(self.config.font_size, self.scale),
            self.config.font_size,
            self.config.font_family,
            self.grid.0,
            self.grid.1
        );
        // The name in the config is a wish; this is the face on the screen. Saying so
        // once is the difference between "the font did not apply" and "that family is
        // not installed".
        let face = renderer.font_name();
        if !self.config.font_family.trim().is_empty()
            && !same_family(face, &self.config.font_family)
        {
            eprintln!(
                "config: the family '{}' is not installed, so '{face}' is drawn instead",
                self.config.font_family
            );
        }
        // Which cut bold text gets: the family's own, or a doubled normal glyph.
        match renderer.bold_face() {
            Some(bold) => eprintln!("config: bold text draws '{bold}'"),
            None => eprintln!(
                "config: '{}' has no bold cut, so bold text is drawn twice",
                renderer.font_name()
            ),
        }
        // The shell shares the device and the frame loop of the grid, so it is built
        // from the renderer, one surface for both.
        let mut shell = Shell::new(
            &window,
            renderer.device(),
            renderer.format(),
            self.scale,
            &self.config.font_family,
        );
        // A Wayland desktop shows its own window menu, with its own actions, and it is
        // the one a right press should bring.
        shell.set_system_menu(system_menu_available(&window));
        // Two layers, two faces. The names are printed, so a machine that draws a face the
        // config did not name says which.
        let (bar_face, _) = shell.faces();
        let grid_face = renderer.face();
        eprintln!("config: the bar draws '{bar_face}', the grid draws '{grid_face}'");
        eprintln!(
            "config: present mode Fifo, the surface offers {:?}",
            renderer.present_modes()
        );
        self.ui = Some(shell);
        self.renderer = Some(renderer);
        // The measurement needs the window's own surface, so it is set up here. Both
        // probes want it: the key one for the shown instant of a frame, the resize one to
        // tell "we drew it late" from "the desk showed it late".
        if self.latency.is_on() || self.resize_log {
            use winit::platform::wayland::WindowExtWayland as _;
            if self.latency.is_on() {
                // A driver sends keys to the focused window, and a window launched from a
                // background process is only marked as demanding attention. Ask for it.
                window.focus_window();
            }
            self.present = window.wayland_surface().and_then(Present::new);
            match &self.present {
                Some(present) => eprintln!(
                    "latency: presentation feedback on (clock {:?})",
                    present.clock()
                ),
                None => eprintln!("latency: no presentation feedback from this compositor"),
            }
        }
        self.window = Some(window);

        let mux = Mux::new(0);
        let first = mux.focused();
        self.mux = Some(mux);
        let rect = self.pane_area();
        if let Err(message) = self.start_session(first, rect) {
            eprintln!("{message}");
            event_loop.exit();
            return;
        }
        self.redraw();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Wake) {
        if let Wake::Config = event {
            self.reload();
            return;
        }
        let mut changed = false;
        for session in self.sessions.values_mut() {
            changed |= session.poll();
        }
        // A pane whose child has ended goes away, and the focus moves. When it was
        // the last pane of the last tab, the window closes.
        let mut ended: Vec<PaneId> = Vec::new();
        for (pane, session) in self.sessions.iter_mut() {
            if session.exit_code().is_some() {
                ended.push(*pane);
            }
        }
        for pane in ended {
            if let Some(mut session) = self.sessions.remove(&pane) {
                session.close();
            }
            let outcome = self.mux.as_mut().and_then(|mux| mux.close_pane(pane));
            match outcome {
                Some(Close::Window) => {
                    event_loop.exit();
                    return;
                }
                Some(_) => self.relayout(),
                None => {}
            }
            changed = true;
        }
        if changed {
            self.latency.on_echo();
            self.redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // The shell sees the event first. What egui uses does not reach the terminal,
        // which is what a text field in the settings panel will need.
        // The edges are the window's own: they answer the pointer before the shell or
        // the terminal do, and a press on one is a resize and nothing else.
        match &event {
            WindowEvent::CursorMoved { position, .. } => self.on_pointer(position.x, position.y),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: winit::event::MouseButton::Left,
                ..
            } if self.edge.is_some() => {
                if let (Some(window), Some(edge)) = (self.window.as_ref(), self.edge) {
                    let _ = window.drag_resize_window(edge.direction());
                }
                return;
            }
            _ => {}
        }
        // The shell hears the input, not the frames. egui asks for a repaint when it is
        // told about `RedrawRequested`, and a frame that asks for the next frame is a
        // window that never rests: it draws at the display's rate for as long as it is
        // open, and a resize has to wait behind those frames.
        let consumed = match (&event, self.ui.as_mut(), self.window.as_ref()) {
            (
                WindowEvent::RedrawRequested | WindowEvent::Moved(_) | WindowEvent::Occluded(_),
                _,
                _,
            ) => false,
            (_, Some(shell), Some(window)) => shell.on_event(window, &event),
            _ => false,
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                self.draw();
                self.handle_bar(event_loop);
            }
            _ if consumed => self.redraw(),
            WindowEvent::Focused(focused) => {
                // The measuring driver sends no key until it sees this, and stops on
                // `false`: the fake-input protocol types into whatever has the focus.
                if self.latency.is_on() {
                    eprintln!("latency: focus {focused}");
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.mods = modifiers.state(),
            WindowEvent::Resized(size) => self.on_resized(size.width, size.height),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.on_scale_changed(scale_factor);
            }
            WindowEvent::KeyboardInput { event, .. } => self.on_key(event_loop, &event),
            _ => {}
        }
        // egui asked for a frame: a hover moved, or the wheel scrolled the tab strip.
        if self.ui.as_ref().is_some_and(|shell| shell.wants_repaint()) {
            self.redraw();
        }
    }
}

/// Maps a winit key to ours. Named keys first, then the character the layout gave.
fn translate(key: &WinitKey) -> Option<Key> {
    match key {
        WinitKey::Named(named) => Some(match named {
            NamedKey::Enter => Key::Enter,
            NamedKey::Tab => Key::Tab,
            NamedKey::Backspace => Key::Backspace,
            NamedKey::Escape => Key::Escape,
            NamedKey::Delete => Key::Delete,
            NamedKey::Insert => Key::Insert,
            NamedKey::Home => Key::Home,
            NamedKey::End => Key::End,
            NamedKey::PageUp => Key::PageUp,
            NamedKey::PageDown => Key::PageDown,
            NamedKey::ArrowUp => Key::Up,
            NamedKey::ArrowDown => Key::Down,
            NamedKey::ArrowLeft => Key::Left,
            NamedKey::ArrowRight => Key::Right,
            NamedKey::Space => Key::Char(' '),
            NamedKey::F1 => Key::Function(1),
            NamedKey::F2 => Key::Function(2),
            NamedKey::F3 => Key::Function(3),
            NamedKey::F4 => Key::Function(4),
            NamedKey::F5 => Key::Function(5),
            NamedKey::F6 => Key::Function(6),
            NamedKey::F7 => Key::Function(7),
            NamedKey::F8 => Key::Function(8),
            NamedKey::F9 => Key::Function(9),
            NamedKey::F10 => Key::Function(10),
            NamedKey::F11 => Key::Function(11),
            NamedKey::F12 => Key::Function(12),
            _ => return None,
        }),
        WinitKey::Character(text) => text.chars().next().map(Key::Char),
        _ => None,
    }
}

/// Whether this window's desktop has a window menu of its own to show. A Wayland desktop
/// does; every other one gets the menu the bar draws.
fn system_menu_available(window: &Window) -> bool {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::wayland::WindowExtWayland as _;
        window.wayland_surface().is_some()
    }
    #[cfg(not(all(unix, not(target_os = "macos"))))]
    {
        let _ = window;
        false
    }
}

/// Whether two family names name the same face, as far as a person is concerned: the case
/// and the spacing do not matter.
fn same_family(a: &str, b: &str) -> bool {
    let normal = |name: &str| {
        name.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(|c| c.to_lowercase())
            .collect::<String>()
    };
    normal(a) == normal(b)
}

/// The font size in physical pixels: the config's size is in logical points, and a
/// display with scale 2 needs twice the pixels for the same apparent size.
pub fn font_pixels(font_size: f32, scale: f64) -> f32 {
    (f64::from(font_size) * scale) as f32
}

/// Starts a watcher over `paths` that wakes the loop for a reload.
fn watch_files(paths: Vec<PathBuf>, proxy: EventLoopProxy<Wake>) -> config::watch::Running {
    config::watch::spawn(paths, config::watch::POLL, move || {
        let _ = proxy.send_event(Wake::Config);
    })
}
