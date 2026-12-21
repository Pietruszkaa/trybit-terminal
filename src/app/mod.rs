//! The event loop: one window, the tabs and splits in it, and the sessions behind
//! them.
//!
//! The window draws one cell grid. `compose` builds that grid from the tab bar and
//! the panes, so the renderer needs to know nothing about tabs, splits or ptys.

pub mod chrome;
pub mod compose;
pub mod latency;
pub mod present;
mod walkthrough;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};

use crate::config::{self, Config, CursorStyle};
use crate::emulator::Progress;
use crate::emulator::{Cell, CursorShape, Geometry, Key, Mods, Policy};
use crate::font::Fonts;
use crate::keys::{self, Action, Chord};
use crate::mux::{Close, Direction, Mux, PaneId, Rect, Side};
use crate::profile::Look;
use crate::pty::CellSize;
use crate::render::Renderer;
use crate::session::Session;
use crate::session_store::{PaneState, WindowState};
use crate::stats::{self, Sampler};
use crate::theme::Theme;
use crate::ui::context_menu::{self, Item as MenuItem};
use crate::ui::controls::snackbar;
use crate::ui::icons;
use crate::ui::layout;
use crate::ui::palette;
use crate::ui::profile_form;
use crate::ui::profile_menu;
use crate::ui::session_notice;
use crate::ui::settings;
use crate::ui::shell::{Listen, Shell};
use crate::ui::sidebar::{self, Sidebar};
use crate::ui::snippet_form;
use crate::ui::snippet_list;
use crate::ui::strings;
use crate::ui::title_bar::{Action as BarAction, Tab};
use crate::ui::walkthrough::model::Tag as WalkTag;
use crate::ui::Chosen;
use compose::{compose_with_cursor, compose_with_cursor_into, pane_area, PaneCursor, PaneView};
use latency::{monotonic_ns, Latency};
use present::Present;
use walkthrough::save_session_file;

/// Why the event loop was woken: a pane has output, or the config file changed.
enum Wake {
    Output,
    Config,
    ExportDir(Option<String>),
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
    /// The look the window draws with now: the global settings with the focused tab's
    /// profile overrides on top. `config` stays the file's values.
    view_theme: Theme,
    /// The profile theme target last applied, so a bad profile theme is tried once.
    view_theme_target: String,
    /// The font request and size the window draws with now.
    view_font: Fonts,
    view_font_size: f32,
    config_path: Option<PathBuf>,
    /// Kept alive for the life of the app; dropping it stops the watcher. It is
    /// replaced when the config starts naming other files.
    watch: Option<config::watch::Running>,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    mux: Option<Mux>,
    sessions: HashMap<PaneId, Session>,
    /// The profile each tab was opened with, by name, so a press on a tile shows the tab
    /// that profile already has instead of opening another.
    tab_profiles: HashMap<PaneId, String>,
    /// True when the last pane or tab was closed on purpose, so the old session file
    /// must not bring it back on the next start.
    session_cleared: bool,
    /// True while a broken session file waits for the user's answer, or was kept: the
    /// exit save must not overwrite it.
    keep_broken_session: bool,
    /// The panes whose session is gone. They keep their place, say so on their screen,
    /// and start again on the next input.
    dead: HashSet<PaneId>,
    cell: CellSize,
    grid: (u16, u16),
    /// The window's scale factor: the config's font size is in logical points, and
    /// the atlas is rasterised at `font_size * scale` physical pixels.
    scale: f64,
    /// The egui shell: the title bar now, the sidebar and the panels next. Held out of
    /// the renderer while a frame is drawn, so both can borrow it.
    ui: Option<Shell>,
    /// What the shell answered last frame. It is acted on with the event loop in hand.
    pending: Option<Chosen>,
    /// The text the pointer selected in the grid, and whether it is still dragging.
    selection: Option<Selection>,
    /// The cell grid the draw path fills, reused between frames.
    screen: Vec<Vec<Cell>>,
    /// One pane's cells while a split tab is composed, reused between frames.
    pane_scratch: Vec<Vec<Cell>>,
    /// True while the primary button is down, so a move extends the selection.
    pointer_down: bool,
    /// The wheel's rows that are not a whole row yet: a trackpad sends small steps.
    wheel: f32,
    /// The right column: whether it is open and how wide it is. Its width is the grid's
    /// to lose, so the app owns it rather than the shell.
    sidebar: Sidebar,
    /// The machine's own numbers for the status bar, read at most once a second.
    sampler: Sampler,
    /// `user@host`, the name a tab carries when its pane has none.
    name: String,
    mods: ModifiersState,
    /// Where the pointer was, in physical pixels, and which edge it is on. The window has
    /// no frame, so the program answers for the edges itself.
    pointer: (f64, f64),
    edge: Option<chrome::Edge>,
    /// True while the pointer is over a link in the grid.
    over_link: bool,
    /// The cursor blink phase: on or off, and when it next changes.
    blink_on: bool,
    blink_at: Instant,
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
    /// True once the shell has the installed font families for the settings panel. The
    /// list is loaded after the first frame, so startup does not wait for it.
    families_loaded: bool,
    /// True after the first draw has polled pending pty output before composing it.
    first_frame_polled: bool,
    /// The real state while the walkthrough runs in front of it.
    walkthrough: Option<walkthrough::Active>,
    /// A config reload that arrived while the walkthrough was open, held for close.
    walkthrough_pending_reload: bool,
    /// True on startup while the first frame of the real window is still to be drawn.
    walkthrough_at_start: bool,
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
        let sidebar = Sidebar::with_visible(config.sidebar);
        let watch = config_path
            .as_ref()
            .map(|path| watch_files(config::watch_paths(path, &config), proxy.clone()));
        let view_theme = config.theme.clone();
        let view_theme_target = config.theme_name.clone();
        let view_font = config.fonts();
        let view_font_size = config.font_size;
        Self {
            proxy,
            config,
            view_theme,
            view_theme_target,
            view_font,
            view_font_size,
            config_path,
            watch,
            window: None,
            renderer: None,
            mux: None,
            sessions: HashMap::new(),
            tab_profiles: HashMap::new(),
            session_cleared: false,
            keep_broken_session: false,
            dead: HashSet::new(),
            cell: CellSize {
                width: 9,
                height: 20,
            },
            grid: (80, 24),
            scale: 1.0,
            ui: None,
            pending: None,
            selection: None,
            screen: Vec::new(),
            pane_scratch: Vec::new(),
            pointer_down: false,
            wheel: 0.0,
            sidebar,
            sampler: {
                let mut sampler = Sampler::new();
                sampler.set_mounts(disk_mounts.clone());
                sampler
            },
            name: stats::user_at_host(),
            mods: ModifiersState::empty(),
            pointer: (0.0, 0.0),
            edge: None,
            over_link: false,
            blink_on: true,
            blink_at: Instant::now() + Duration::from_millis(530),
            frame_timing: std::env::var_os("TRYBIT_FRAME_TIMING").is_some(),
            resize_log: std::env::var_os("TRYBIT_RESIZE_LOG").is_some(),
            resized_at: None,
            shell: std::env::var("SHELL").unwrap_or_else(|_| "sh".to_string()),
            latency: Latency::from_env(),
            present: None,
            families_loaded: false,
            first_frame_polled: false,
            walkthrough: None,
            walkthrough_pending_reload: false,
            walkthrough_at_start: false,
        }
    }

    fn pane_area(&self) -> Rect {
        pane_area(self.grid)
    }

    /// The bar's height in physical pixels. The tab bar is always shown.
    fn bar_px(&self) -> u32 {
        layout::bar_height(self.scale, true)
    }

    /// The status bar's height in physical pixels. Zero when it is switched off.
    fn status_px(&self) -> u32 {
        layout::status_height(self.scale, self.config.status_bar)
    }

    /// The sidebar's footprint in physical pixels: the slim rail, or none when hidden.
    /// The names that float out of the rail take no room of their own.
    fn sidebar_px(&self) -> u32 {
        layout::sidebar_width(self.scale, self.sidebar.width())
    }

    /// The empty border the grid keeps from every edge of the window, in pixels.
    fn margin_px(&self) -> u32 {
        (f64::from(self.config.margin) * self.scale).round() as u32
    }

    /// How far the grid moves right when the rail is shown on the left, in pixels.
    fn grid_left_px(&self) -> u32 {
        layout::sidebar_offset(self.scale, self.sidebar.width(), self.config.sidebar_side)
    }

    /// The grid's top left corner and one cell's size, in physical pixels.
    fn grid_geometry(&self) -> ((u32, u32), (u32, u32)) {
        (
            (
                self.margin_px() + self.grid_left_px(),
                self.bar_px() + self.margin_px(),
            ),
            (u32::from(self.cell.width), u32::from(self.cell.height)),
        )
    }

    /// The focused pane's rectangle in logical points, when its tab holds more than one
    /// pane: the window marks it so the focus is visible even when the cursor is hidden.
    fn focus_marker(&self) -> Option<egui::Rect> {
        let mux = self.mux.as_ref()?;
        let tab = mux.active_tab();
        if tab.pane_count() < 2 {
            return None;
        }
        let rect = tab
            .rects(self.pane_area())
            .into_iter()
            .find(|(pane, _)| *pane == mux.focused())?
            .1;
        let (origin, cell) = self.grid_geometry();
        let (x, y, width, height) = layout::pane_points(rect, origin, cell, self.scale);
        Some(egui::Rect::from_min_size(
            egui::pos2(x, y),
            egui::vec2(width, height),
        ))
    }

    /// The pane of the active tab under a point in physical pixels.
    fn pane_at(&self, x: f64, y: f64) -> Option<PaneId> {
        let mux = self.mux.as_ref()?;
        let rects = mux.active_tab().rects(self.pane_area());
        let (origin, cell) = self.grid_geometry();
        layout::pane_at(&rects, origin, cell, x, y)
    }

    /// Gives the focus to the pane the pointer is on.
    fn focus_pane_at(&mut self, x: f64, y: f64) {
        let Some(pane) = self.pane_at(x, y) else {
            return;
        };
        if self.mux.as_mut().is_some_and(|mux| mux.focus_pane(pane)) {
            self.relayout();
        }
    }

    /// Moves the focus to the pane next in `direction`, when the active tab has one.
    fn focus_direction(&mut self, direction: Direction) {
        let area = self.pane_area();
        if let Some(mux) = &mut self.mux {
            mux.focus_direction(direction, area);
        }
        self.relayout();
    }

    /// Puts the tab switcher away when it is out, and asks for a new frame.
    fn close_switcher(&mut self) {
        if self.ui.as_ref().is_some_and(Shell::switcher_open) {
            if let Some(shell) = &mut self.ui {
                shell.close_switcher();
            }
            self.redraw();
        }
    }

    /// The cell grid a window of `size` holds between the two bars and the margin.
    fn grid_for(&self, size: winit::dpi::PhysicalSize<u32>) -> (u16, u16) {
        layout::grid_for(
            (size.width, size.height),
            (u32::from(self.cell.width), u32::from(self.cell.height)),
            self.bar_px(),
            self.status_px(),
            self.sidebar_px(),
            self.margin_px(),
        )
    }

    /// Takes the grid the window has now. A sidebar that opened, closed or was dragged
    /// moves the grid's right edge, and every pane follows it.
    fn fit_grid(&mut self) {
        let Some(size) = self.window.as_ref().map(|window| window.inner_size()) else {
            return;
        };
        let grid = self.grid_for(size);
        if grid == self.grid {
            return;
        }
        self.grid = grid;
        self.relayout();
    }

    /// The tabs as the bar shows them: a title, and whether it is the active one.
    ///
    /// A tab is named by where it goes: the profile's name when it was opened with one,
    /// else `user@host`. A program's own escape-sequence title is not used.
    fn tabs(&self) -> Vec<Tab> {
        let Some(mux) = &self.mux else {
            return Vec::new();
        };
        mux.tabs()
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let default = self.profile_of(tab).unwrap_or(&self.name);
                Tab {
                    title: tab.name.clone().unwrap_or_else(|| default.to_string()),
                    active: index == mux.active(),
                    pinned: tab.pinned,
                    custom: tab.name.is_some(),
                }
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

    /// Starts a session for `pane` at `rect` in the configured shell.
    fn start_session(&mut self, pane: PaneId, rect: Rect) -> Result<(), String> {
        let shell = self.shell.clone();
        self.start_session_with(pane, rect, &shell, &[], &[])
    }

    /// Starts a session for `pane` at `rect` in `program`, with `args` and extra
    /// environment values.
    fn start_session_with(
        &mut self,
        pane: PaneId,
        rect: Rect,
        program: &str,
        args: &[String],
        env: &[(String, String)],
    ) -> Result<(), String> {
        self.start_session_in(pane, rect, program, args, env, None)
    }

    /// Starts a session in `cwd` when one is given: a restored plain shell returns to
    /// the directory it was working in.
    fn start_session_in(
        &mut self,
        pane: PaneId,
        rect: Rect,
        program: &str,
        args: &[String],
        env: &[(String, String)],
        cwd: Option<&Path>,
    ) -> Result<(), String> {
        let proxy = self.proxy.clone();
        let policy = Policy {
            scrollback: self.config.scrollback,
        };
        let mut session = Session::spawn_with_env_in(
            program,
            args,
            env,
            cwd,
            self.geometry(rect),
            self.cell,
            policy,
            move || {
                let _ = proxy.send_event(Wake::Output);
            },
        )?;
        session.set_theme(&self.view_theme);
        self.sessions.insert(pane, session);
        Ok(())
    }

    /// Gives every pane the size of its rectangle, so each pty has its own size. The
    /// focused tab's profile may change the window's look before the panes are sized.
    fn relayout(&mut self) {
        self.refresh_look(false);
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
        let shell = self.shell.clone();
        let _ = self.new_tab_with(&shell, &[]);
    }

    /// Adds a tab and starts `program` in it, with `args`. Answers the tab's focus pane.
    fn new_tab_with(&mut self, program: &str, args: &[String]) -> Option<PaneId> {
        self.new_tab_with_env(program, args, &[], None)
    }

    /// Adds a tab and starts `program` with `args`, extra environment values and an
    /// optional profile name. The profile look is applied before the child starts, so the
    /// pty gets the grid the profile's font makes from the first frame.
    fn new_tab_with_env(
        &mut self,
        program: &str,
        args: &[String],
        env: &[(String, String)],
        profile: Option<&str>,
    ) -> Option<PaneId> {
        let pane = {
            let mux = self.mux.as_mut()?;
            let pane = mux.next_pane();
            mux.new_tab(pane);
            pane
        };
        if let Some(name) = profile {
            self.tab_profiles.insert(pane, name.to_string());
        }
        self.refresh_look(false);
        let rect = self.pane_area();
        if let Err(message) = self.start_session_with(pane, rect, program, args, env) {
            eprintln!("{message}");
            if profile.is_some() {
                self.tab_profiles.remove(&pane);
            }
        }
        self.relayout();
        Some(pane)
    }

    /// A press on a profile's tile: shows the last tab that profile opened, or opens a
    /// tab when it has none. A Shift press always opens another tab.
    fn new_tab_with_profile(&mut self, index: usize, new_tab: bool) {
        let Some(profile) = self.config.profiles.get(index).cloned() else {
            return;
        };
        if !new_tab {
            // Every pane of the tab is asked, because a split moves the tab's focus to
            // a pane that was not there when the profile opened it.
            let found = self.mux.as_ref().and_then(|mux| {
                mux.tabs().iter().position(|tab| {
                    tab.panes().iter().any(|pane| {
                        self.tab_profiles
                            .get(pane)
                            .is_some_and(|name| *name == profile.name)
                    })
                })
            });
            if let Some(found) = found {
                let changed = self.mux.as_mut().is_some_and(|mux| mux.select_tab(found));
                self.record_recent_profile(&profile.name);
                if changed {
                    self.relayout();
                } else {
                    self.redraw();
                }
                return;
            }
        }
        let Some((program, args)) = profile.start(&self.config.profiles) else {
            eprintln!("profile {}: nothing to start", profile.name);
            return;
        };
        let env = self.profile_env(&profile);
        let pane = self.new_tab_with_env(&program, &args, &env, Some(&profile.name));
        if pane.is_some_and(|pane| self.sessions.contains_key(&pane)) {
            self.record_recent_profile(&profile.name);
        }
    }

    /// Remembers a profile as the most recently opened one, newest first.
    fn record_recent_profile(&mut self, name: &str) {
        self.config.recent_profiles.retain(|recent| recent != name);
        self.config.recent_profiles.insert(0, name.to_string());
        self.config.recent_profiles.truncate(12);
        self.save_config();
    }

    /// The cell under a point in physical pixels, or `None` when the point is not on
    /// the grid: the bars, the margin and the space beside the last column are not the
    /// terminal.
    fn cell_at(&self, x: f64, y: f64) -> Option<CellPoint> {
        let window = self.window.as_ref()?;
        let size = window.inner_size();
        let (width, height) = (f64::from(self.cell.width), f64::from(self.cell.height));
        if width == 0.0 || height == 0.0 {
            return None;
        }
        let bar = f64::from(self.bar_px());
        let status = f64::from(self.status_px());
        let left = f64::from(self.grid_left_px());
        let margin = f64::from(self.margin_px());
        if x < left + margin || y < bar + margin || y >= f64::from(size.height) - status - margin {
            return None;
        }
        let col = ((x - left - margin) / width).floor();
        let row = ((y - bar - margin) / height).floor();
        let (cols, rows) = self.grid;
        if col < 0.0 || row < 0.0 || col >= f64::from(cols) || row >= f64::from(rows) {
            return None;
        }
        Some(CellPoint {
            row: row as usize,
            col: col as usize,
        })
    }

    /// Takes the cell under the pointer as the other end of the selection.
    fn extend_selection(&mut self) {
        let Some(point) = self.cell_at(self.pointer.0, self.pointer.1) else {
            return;
        };
        let first_line = self.visible_first_line();
        let point = CellPoint {
            row: point.row + first_line,
            col: point.col,
        };
        let Some(selection) = &mut self.selection else {
            return;
        };
        if selection.head == point {
            return;
        }
        selection.head = point;
        self.redraw();
    }

    /// The physical line number of the focused pane's top visible row.
    fn visible_first_line(&self) -> usize {
        self.mux
            .as_ref()
            .and_then(|mux| self.sessions.get(&mux.focused()))
            .map(Session::visible_first_line)
            .unwrap_or(0)
    }

    /// The last column of `line` that holds a character other than a space.
    fn text_end(line: &[Cell]) -> Option<usize> {
        line.iter().rposition(|cell| cell.ch != ' ')
    }

    /// The selection as the cells it really covers: blank lines above and below it are
    /// not part of it, and neither is the empty space right of the last character. So a
    /// drag that ends in the empty screen selects only the text it passed over.
    fn selection_bounds(&self, screen: &[Vec<Cell>]) -> Option<(CellPoint, CellPoint)> {
        let (start, end) = self
            .selection?
            .bounds(screen.len(), self.visible_first_line())?;
        let has_text = |row: usize| Self::text_end(&screen[row]).is_some();
        let start_row = (start.row..=end.row).find(|&row| has_text(row))?;
        let end_row = (start_row..=end.row).rev().find(|&row| has_text(row))?;
        let start_col = if start_row == start.row { start.col } else { 0 };
        let start_col = start_col.min(Self::text_end(&screen[start_row])?);
        let end_col = if end_row == end.row {
            end.col
        } else {
            screen[end_row].len().saturating_sub(1)
        };
        let end_col = end_col.min(Self::text_end(&screen[end_row])?);
        if start_row == end_row && start_col > end_col {
            return None;
        }
        Some((
            CellPoint {
                row: start_row,
                col: start_col,
            },
            CellPoint {
                row: end_row,
                col: end_col,
            },
        ))
    }

    /// Paints the selection behind the text of the frame: the theme's selection colour,
    /// at the share `SELECTION_ALPHA` gives it.
    fn paint_selection(&self, screen: &mut [Vec<Cell>]) {
        let Some((start, end)) = self.selection_bounds(screen) else {
            return;
        };
        let tint = self.view_theme.terminal.selection;
        let alpha = crate::theme::SELECTION_ALPHA;
        for (row, line) in screen
            .iter_mut()
            .enumerate()
            .take(end.row + 1)
            .skip(start.row)
        {
            let len = line.len();
            let from = (if row == start.row { start.col } else { 0 }).min(len);
            let to = if row == end.row {
                (end.col + 1).min(len)
            } else {
                len
            };
            if from >= to {
                continue;
            }
            for cell in &mut line[from..to] {
                cell.bg = cell.bg.blend(tint, alpha);
            }
        }
    }

    /// The selected text as a person would copy it: one line per row, trailing spaces
    /// dropped, and nothing when no cell is selected.
    fn selection_text(&self) -> Option<String> {
        let screen = self.compose();
        let (start, end) = self.selection_bounds(&screen)?;
        let mut lines = Vec::with_capacity(end.row - start.row + 1);
        for (row, line) in screen.iter().enumerate().take(end.row + 1).skip(start.row) {
            let from = if row == start.row { start.col } else { 0 };
            let to = if row == end.row {
                (end.col + 1).min(line.len())
            } else {
                line.len()
            };
            let text: String = line
                .get(from..to)
                .unwrap_or_default()
                .iter()
                .map(|cell| cell.ch)
                .collect();
            lines.push(text.trim_end().to_string());
        }
        Some(lines.join("\n"))
    }

    /// Puts the selected text on the clipboard.
    fn copy_selection(&mut self) {
        let Some(text) = self.selection_text() else {
            return;
        };
        if text.is_empty() {
            return;
        }
        if let Err(message) = crate::clipboard::copy(&text) {
            eprintln!("{message}");
        }
        self.walkthrough_note(WalkTag::TerminalCopied);
    }

    /// Records a try action for the open walkthrough.
    fn walkthrough_note(&mut self, tag: WalkTag) {
        if let Some(shell) = &mut self.ui {
            if shell.walkthrough_open() {
                shell.walkthrough_note(tag);
            }
        }
    }

    /// Sends the clipboard's text to the focused program.
    fn paste(&mut self) {
        let text = match crate::clipboard::paste() {
            Ok(text) => text,
            Err(message) => {
                eprintln!("{message}");
                return;
            }
        };
        if text.is_empty() {
            return;
        }
        let focus = self.mux.as_ref().map(Mux::focused);
        if let Some(pane) = focus {
            if let Some(session) = self.sessions.get_mut(&pane) {
                // A paste is input: the view goes back to the newest line first.
                session.scroll_to_bottom();
                if let Err(message) = session.paste(&text) {
                    eprintln!("pane {pane}: {message}");
                }
            }
        }
        self.walkthrough_note(WalkTag::TerminalPasted);
        self.redraw();
    }

    /// Puts the directory the focused program works in on the clipboard.
    fn copy_path(&mut self) {
        let focus = self.mux.as_ref().map(Mux::focused);
        let path = focus
            .and_then(|pane| self.sessions.get(&pane))
            .and_then(Session::cwd);
        match path {
            Some(path) => {
                if let Err(message) = crate::clipboard::copy(&path.display().to_string()) {
                    eprintln!("{message}");
                }
            }
            None => eprintln!("copy path: the program's directory cannot be read"),
        }
    }

    /// Shows a short message in the shared snackbar at the bottom center of the window.
    fn notify(&mut self, message: snackbar::Message) {
        if let Some(shell) = &mut self.ui {
            shell.notify(message);
        }
        self.redraw();
    }

    fn notify_info(&mut self, text: impl Into<String>) {
        self.notify(snackbar::Message::info(text));
    }

    fn notify_error(&mut self, text: impl Into<String>) {
        self.notify(snackbar::Message::error(text));
    }

    /// Where an export goes: the directory the config names, with a leading `~` read as
    /// the home directory, or else beside the program, or else the home directory.
    fn export_dir(&self) -> Option<PathBuf> {
        let named = self.config.export_dir.trim();
        if !named.is_empty() {
            let home = || std::env::var_os("HOME").map(PathBuf::from);
            return match named.strip_prefix("~") {
                Some(rest) => Some(home()?.join(rest.trim_start_matches('/'))),
                None => Some(PathBuf::from(named)),
            };
        }
        let focus = self.mux.as_ref().map(Mux::focused);
        focus
            .and_then(|pane| self.sessions.get(&pane))
            .and_then(Session::cwd)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
    }

    /// Writes the visible screen to a file, and says where in a bottom-center notice.
    fn export(&mut self) {
        let screen = self.compose();
        let text = screen
            .iter()
            .map(|line| {
                let text: String = line.iter().map(|cell| cell.ch).collect();
                text.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        let dir = self.export_dir().unwrap_or_else(|| PathBuf::from("."));
        if !self.config.export_dir.trim().is_empty() {
            if let Err(message) = std::fs::create_dir_all(&dir) {
                eprintln!("export: cannot create {}: {message}", dir.display());
                self.notify_error(format!("{} {message}", strings::EXPORT_FAILED));
                return;
            }
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|since| since.as_secs())
            .unwrap_or(0);
        let path = dir.join(format!("trybit-{stamp}.txt"));
        match std::fs::write(&path, text) {
            Ok(()) => {
                eprintln!("export: wrote {}", path.display());
                self.notify_info(format!("{} {}", strings::EXPORT_WROTE, path.display()));
            }
            Err(message) => {
                eprintln!("export: cannot write {}: {message}", path.display());
                self.notify_error(format!("{} {message}", strings::EXPORT_FAILED));
            }
        }
    }

    /// Splits the focused pane and starts a session in the new one, which sits on `side`
    /// of the old pane and takes the focus.
    fn split_side(&mut self, side: Side) {
        let Some(mux) = &mut self.mux else {
            return;
        };
        let pane = mux.next_pane();
        if let Err(message) = mux.split_side(pane, side) {
            eprintln!("{message}");
            return;
        }
        let rect = self.pane_area();
        if let Err(message) = self.start_session(pane, rect) {
            eprintln!("{message}");
        }
        self.walkthrough_note(WalkTag::SplitPanes);
        self.relayout();
    }

    /// Starts a fresh plain shell in `pane` during the walkthrough, so a closed or ended
    /// last demo tab leaves one live tab and does not close the window.
    fn restart_demo_pane(&mut self, pane: PaneId) {
        if let Some(mut session) = self.sessions.remove(&pane) {
            session.close();
        }
        self.dead.remove(&pane);
        self.tab_profiles.remove(&pane);
        let rect = self.pane_area();
        if let Err(message) = self.start_session(pane, rect) {
            eprintln!("walkthrough: {message}");
        }
        self.relayout();
    }

    /// Closes the focused pane, or the window when it was the last one. A pinned tab
    /// with one pane stays open; a split in a pinned tab can still lose a pane.
    fn close_pane(&mut self, event_loop: &ActiveEventLoop) {
        let Some(mux) = &mut self.mux else {
            return;
        };
        let target = mux.focused();
        let Some(outcome) = mux.close_focused_requested() else {
            return;
        };
        match outcome {
            Close::Window => match close_plan(outcome, target, self.walkthrough.is_some()) {
                // A demo pane that ends does not close the window during the walkthrough.
                ClosePlan::Restart(pane) => self.restart_demo_pane(pane),
                ClosePlan::ExitWindow => {
                    self.session_cleared = true;
                    event_loop.exit();
                }
                ClosePlan::Removed => {}
            },
            Close::Tab(_) => {
                if let Some(mut session) = self.sessions.remove(&target) {
                    session.close();
                }
                self.dead.remove(&target);
                self.tab_profiles.remove(&target);
                self.relayout();
            }
            Close::Pane(pane) => {
                if let Some(mut session) = self.sessions.remove(&pane) {
                    session.close();
                }
                self.dead.remove(&pane);
                self.tab_profiles.remove(&pane);
                self.relayout();
            }
        }
    }

    /// Reads the config and the theme again. A file that does not parse leaves the
    /// last good settings in force; the window never stops for a typo.
    fn reload(&mut self) {
        // A reload during the walkthrough is held: the demo keeps the config it started
        // with, and the latest real config applies when the walkthrough closes.
        if self.walkthrough.is_some() {
            self.walkthrough_pending_reload = true;
            return;
        }
        let Some(path) = self.config_path.clone() else {
            return;
        };
        match Config::load(&path) {
            Ok(config) => {
                let old = self.config.clone();
                eprintln!("config: reloaded {}", path.display());
                self.config = config;
                if !self.config.restore_session {
                    self.keep_broken_session = false;
                    self.remove_session_file();
                }
                self.sampler.set_mounts(self.config.disk_mounts.clone());
                // A font that does not build stays out of the config, so the file and the
                // window never disagree about the font that is on screen.
                if !self.refresh_look(true) {
                    self.config = self.config.clone().keep_font_of(&old);
                    self.refresh_look(true);
                }
                self.retarget_watch();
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

    /// The directory the config file lives in, where a named theme file resolves from.
    fn config_dir(&self) -> PathBuf {
        self.config_path
            .as_ref()
            .and_then(|path| path.parent())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."))
    }

    /// The environment for a profile's child: the askpass helper and the keyring entry
    /// name when the profile has a password reference. The secret never enters it.
    fn profile_env(&self, profile: &config::Profile) -> Vec<(String, String)> {
        let Some(ssh) = &profile.ssh else {
            return Vec::new();
        };
        let helper = crate::ssh::askpass_helper();
        if ssh
            .password
            .as_deref()
            .map(str::trim)
            .is_some_and(|entry| !entry.is_empty())
            && helper.is_none()
        {
            eprintln!(
                "ssh: {} not found beside the program; ssh will ask for the password in the terminal",
                crate::ssh::ASKPASS_BINARY
            );
        }
        crate::ssh::env(ssh, helper.as_deref())
    }

    /// Brings the window's look in line with the focused tab's profile: theme, font and
    /// the renderer's background. Answers false when a font did not build and the old one
    /// was kept.
    fn refresh_look(&mut self, theme_dirty: bool) -> bool {
        let active = self.active_profile();
        let profile = active.and_then(|name| {
            self.config
                .profiles
                .iter()
                .find(|profile| profile.name == name)
        });
        let look = Look::resolve(&self.config, profile);
        if theme_dirty || self.view_theme_target != look.theme_name {
            self.view_theme_target = look.theme_name.clone();
            let theme = if look.theme_name == self.config.theme_name {
                self.config.theme.clone()
            } else {
                let dir = self.config_dir();
                match Theme::load(&look.theme_name, &dir) {
                    Ok(theme) => theme,
                    Err(message) => {
                        eprintln!("profile: {message}; keeping the global theme");
                        self.config.theme.clone()
                    }
                }
            };
            self.view_theme = theme;
            if let Some(renderer) = self.renderer.as_mut() {
                renderer.set_background(self.view_theme.terminal.background);
            }
            for session in self.sessions.values_mut() {
                session.set_theme(&self.view_theme);
            }
        }
        let font = look.fonts();
        if self.view_font == font && self.view_font_size == look.font_size {
            return true;
        }
        let previous_font = self.view_font.clone();
        let previous_size = self.view_font_size;
        self.view_font = font;
        self.view_font_size = look.font_size;
        if !self.apply_font() {
            self.view_font = previous_font;
            self.view_font_size = previous_size;
            return false;
        }
        true
    }

    /// Rasterises the configured font again and takes the new cell size and grid.
    /// The window, the device and the surface stay. A font that does not build
    /// leaves the old one in place, exactly as at start, and answers false.
    fn apply_font(&mut self) -> bool {
        let size = font_pixels(self.view_font_size, self.scale);
        let fonts = self.view_font.clone();
        let Some(renderer) = self.renderer.as_mut() else {
            return false;
        };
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
            shell.set_font(&self.view_font.family);
            let (bar_face, grid_face) = shell.faces();
            eprintln!("config: the bar draws '{bar_face}', the grid draws '{grid_face}'");
        }
        if let Some(size) = self.window.as_ref().map(|window| window.inner_size()) {
            self.grid = self.grid_for(size);
        }
        // The cut on the screen, and the one bold text gets: a weight setting that found
        // no bold face is the difference between a real bold and a thickened shape.
        match &bold_face {
            Some(bold) => eprintln!("config: bold text draws '{bold}'"),
            None => {
                eprintln!("config: '{face}' has no bold cut, so bold text thickens the normal face")
            }
        }
        eprintln!(
            "config: font {} at {} gave a {}x{} cell, grid {}x{}",
            if self.view_font.family.is_empty() {
                "the default monospace"
            } else {
                &self.view_font.family
            },
            size,
            self.cell.width,
            self.cell.height,
            self.grid.0,
            self.grid.1
        );
        // Saying so once is the difference between "the font did not apply" and "that
        // family is not installed".
        if !self.view_font.family.trim().is_empty() && !same_family(&face, &self.view_font.family) {
            eprintln!(
                "config: the family '{}' is not installed, so '{face}' is drawn instead",
                self.view_font.family
            );
        }
        true
    }

    /// Builds the cell grid the window draws, with the default block cursor.
    fn compose(&self) -> Vec<Vec<Cell>> {
        self.compose_with(CursorStyle::Block, true)
    }

    /// Builds the cell grid with the configured cursor shape, and without the cursor
    /// while it blinks off.
    fn compose_with(&self, style: CursorStyle, show_cursor: bool) -> Vec<Vec<Cell>> {
        let Some(mux) = &self.mux else {
            return Vec::new();
        };
        let shape = match style {
            CursorStyle::Block => CursorShape::Block,
            CursorStyle::Bar => CursorShape::Bar,
            CursorStyle::Underline => CursorShape::Underline,
        };
        compose_with_cursor(mux, self.grid, &self.view_theme, shape, |pane| {
            self.sessions.get(&pane).map(|session| PaneView {
                cells: session.cells(),
                cursor: if show_cursor {
                    session.cursor_cell()
                } else {
                    None
                },
            })
        })
    }

    /// Builds the active tab's grid into `self.screen` and reuses its row buffers.
    fn compose_into(&mut self, style: CursorStyle, show_cursor: bool) {
        let Some(mux) = self.mux.as_ref() else {
            self.screen.clear();
            return;
        };
        let shape = match style {
            CursorStyle::Block => CursorShape::Block,
            CursorStyle::Bar => CursorShape::Bar,
            CursorStyle::Underline => CursorShape::Underline,
        };
        let sessions = &mut self.sessions;
        compose_with_cursor_into(
            mux,
            self.grid,
            &self.view_theme,
            shape,
            &mut self.screen,
            &mut self.pane_scratch,
            |pane, cells| {
                let session = sessions.get_mut(&pane)?;
                session.fill_cells(cells);
                Some(PaneCursor {
                    cursor: if show_cursor {
                        session.cursor_cell()
                    } else {
                        None
                    },
                })
            },
        );
    }

    /// True while the focused pane shows a cursor, so the blink timer only runs then.
    fn cursor_visible(&self) -> bool {
        self.mux
            .as_ref()
            .and_then(|mux| self.sessions.get(&mux.focused()))
            .is_some_and(|session| session.cursor_cell().is_some())
    }

    /// Starts the cursor's visible phase again, as input does.
    fn reset_blink(&mut self) {
        self.blink_on = true;
        self.blink_at = Instant::now() + Duration::from_millis(530);
    }

    /// Sends a key to the focused pane, or runs a shortcut.
    fn on_key(&mut self, event_loop: &ActiveEventLoop, event: &KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        self.reset_blink();
        // A chord the shell waits for is caught before anything else: the settings panel
        // or the snippet popup has the keys while it listens, so the key runs nothing but
        // the chord it becomes.
        if let Some(listen) = self.ui.as_ref().and_then(Shell::listening) {
            let ctrl = self.mods.control_key();
            let shift = self.mods.shift_key();
            let alt = self.mods.alt_key();
            match chord_key(&event.logical_key) {
                // Escape alone keeps the chord that was there.
                Some(key) if key == "Escape" && !ctrl && !shift && !alt => {
                    if let Some(shell) = &mut self.ui {
                        shell.stop_listening(None);
                    }
                    self.redraw();
                }
                Some(key) => {
                    let chord = Chord {
                        ctrl,
                        shift,
                        alt,
                        key,
                    };
                    match listen {
                        Listen::Key(action) => self.catch_chord(action, chord),
                        Listen::Snippet => self.catch_snippet_chord(chord),
                    }
                }
                // A bare modifier is not a chord: the wait goes on for the next key.
                None => {}
            }
            return;
        }
        // Escape closes the terminal's menu, or the settings panel. With both shut it goes
        // to the program, as every other key does. During the walkthrough it closes a
        // live popup or the settings panel, and never the walkthrough itself.
        if event.logical_key == WinitKey::Named(NamedKey::Escape)
            && self
                .ui
                .as_ref()
                .is_some_and(|shell| shell.menu_open() || shell.settings_open())
        {
            self.latency.on_action("escape");
            if let Some(shell) = &mut self.ui {
                shell.escape();
            }
            self.redraw();
            return;
        }
        // A popup or a text field of the shell holds the keys: they are egui's, not the
        // program's. Escape above still closes what the shell draws.
        if self.ui.as_ref().is_some_and(Shell::typing) {
            return;
        }
        let ctrl = self.mods.control_key();
        let shift = self.mods.shift_key();
        let alt = self.mods.alt_key();
        // The window's own chords: the file says which key runs which action. A chord no
        // action holds falls through to the program, as every other key does.
        if let Some(key) = chord_key(&event.logical_key) {
            let chord = Chord {
                ctrl,
                shift,
                alt,
                key,
            };
            let text = chord.text();
            if let Some(action) = self.config.keys.action(&text) {
                self.run_action(event_loop, action);
                return;
            }
            // A snippet's own chord types it into the focused pane, as a press on its row
            // does. Snippets with separate profiles may share a chord, so the focused
            // tab's profile picks the one that runs.
            let profile = self.active_profile();
            if let Some(index) = self.config.snippets.iter().position(|snippet| {
                snippet
                    .key
                    .as_deref()
                    .is_some_and(|key| Chord::same(key, &text))
                    && (snippet.pins.is_empty()
                        || profile.is_some_and(|name| snippet.pins.iter().any(|pin| pin == name)))
            }) {
                self.run_snippet(index, false);
                return;
            }
        }
        if ctrl && shift && !alt {
            match event.logical_key {
                WinitKey::Named(NamedKey::ArrowLeft) => return self.resize(-0.05),
                WinitKey::Named(NamedKey::ArrowRight) => return self.resize(0.05),
                _ => {}
            }
        }
        // Ctrl+Tab walks the tabs and Ctrl+Shift+Tab walks them back. The switcher shows
        // the list while Ctrl is held, so the hand sees where it is before it lets go.
        if ctrl && !alt {
            if let WinitKey::Named(NamedKey::Tab) = event.logical_key {
                let Some(mux) = &mut self.mux else {
                    return;
                };
                if shift {
                    mux.previous_tab();
                } else {
                    mux.next_tab();
                }
                let active = mux.active();
                let count = mux.tabs().len();
                self.relayout();
                if let Some(shell) = &mut self.ui {
                    shell.follow_tabs(active, count);
                }
                self.redraw();
                return;
            }
        }
        // Any other key lets the switcher go: the walk is over, the tab it left stands.
        self.close_switcher();
        // During the walkthrough only the terminal live region takes terminal keys; on
        // other steps the keys of the card and scrim do nothing to the demo shell.
        let terminal_live = self
            .ui
            .as_ref()
            .is_none_or(|shell| !shell.walkthrough_open() || shell.walkthrough_terminal_live());
        if !terminal_live {
            return;
        }
        // Shift with PageUp, PageDown or End moves the view over the scrollback, so the
        // wheel is not the only way to read it. A page keeps one line of the old view.
        if shift && !ctrl && !alt {
            let page = self.grid.1.saturating_sub(1).max(1) as isize;
            match event.logical_key {
                WinitKey::Named(NamedKey::PageUp) => return self.scroll_view(page),
                WinitKey::Named(NamedKey::PageDown) => return self.scroll_view(-page),
                WinitKey::Named(NamedKey::End) => return self.scroll_to_bottom(),
                _ => {}
            }
        }
        let Some(key) = translate(&event.logical_key) else {
            return;
        };
        // A pane whose connection was lost starts again on the first key that would go to
        // the program. The window's own chords above still work in it, and so does every
        // other shortcut that is not a chord of the file.
        if let Some(pane) = self.mux.as_ref().map(Mux::focused) {
            if self.dead.contains(&pane) {
                self.reconnect(pane);
                return;
            }
        }
        let mods = Mods { ctrl, alt, shift };
        let focus = self.mux.as_ref().map(Mux::focused);
        if let Some(pane) = focus {
            let mut sent = false;
            if let Some(session) = self.sessions.get_mut(&pane) {
                // A key puts the view back on the newest line, as a terminal does.
                session.scroll_to_bottom();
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

    /// Does what the shell answered on the last frame. It needs the event loop, which
    /// the frame itself does not have.
    fn handle_ui(&mut self, event_loop: &ActiveEventLoop) {
        let Some(chosen) = self.pending.take() else {
            return;
        };
        match chosen {
            Chosen::Bar(action) => self.handle_bar(event_loop, action),
            Chosen::Terminal(item) => self.handle_menu(event_loop, item),
            Chosen::Sidebar(event) => self.handle_sidebar(event),
            Chosen::ProfileMenu(item) => self.handle_profile_menu(item),
            Chosen::Profile(answer) => match answer {
                profile_form::Answer::Save { editing, profile } => {
                    self.save_profile(editing, *profile)
                }
                profile_form::Answer::Cancel => {}
                profile_form::Answer::Migrate { index, snippet } => {
                    self.migrate_profile(index, *snippet)
                }
                profile_form::Answer::Import(profiles) => {
                    let before = self.config.profiles.len();
                    for profile in profiles {
                        if !self
                            .config
                            .profiles
                            .iter()
                            .any(|existing| existing.name == profile.name)
                        {
                            self.config.profiles.push(profile);
                        }
                    }
                    let added = self.config.profiles.len() - before;
                    let saved = self.save_config();
                    self.refresh_look(false);
                    self.relayout();
                    if saved {
                        let word = if added == 1 {
                            strings::PROFILE_IMPORTED_ONE
                        } else {
                            strings::PROFILES_IMPORTED
                        };
                        self.notify_info(format!("{added} {word}"));
                    }
                    self.redraw();
                }
                profile_form::Answer::Error(message) => self.notify_error(message),
            },
            Chosen::Settings(change) => {
                if !matches!(
                    change,
                    settings::Change::OnboardingAgain
                        | settings::Change::SnippetNew
                        | settings::Change::SnippetEdit(_)
                        | settings::Change::ExportDirChoose
                ) {
                    self.walkthrough_note(WalkTag::SettingsChanged);
                }
                self.apply_setting(change)
            }
            Chosen::Session(choice) => {
                if choice == session_notice::Choice::Delete {
                    self.keep_broken_session = false;
                    self.remove_session_file();
                }
                self.redraw();
            }
            Chosen::OnboardingDone => self.close_walkthrough(),
            Chosen::Palette(action) => self.run_palette(event_loop, action),
            Chosen::Switcher(index) => {
                let changed = self.mux.as_mut().is_some_and(|mux| mux.select_tab(index));
                if changed {
                    self.relayout();
                }
            }
            Chosen::Snippets(event) => self.handle_snippets(event),
            Chosen::SnippetRun(index) => self.run_snippet(index, false),
            Chosen::Snippet(answer) => match answer {
                snippet_form::Answer::Save { editing, snippet } => {
                    self.save_snippet(editing, snippet)
                }
                snippet_form::Answer::Delete(index) => {
                    if index < self.config.snippets.len() {
                        self.config.snippets.remove(index);
                        if self.save_config() {
                            self.notify_info(strings::SNIPPET_DELETED);
                        }
                    }
                    self.redraw();
                }
                snippet_form::Answer::Cancel => {}
            },
        }
    }

    /// Does what the snippet list answered.
    fn handle_snippets(&mut self, event: snippet_list::Event) {
        match event {
            snippet_list::Event::Run { index, enter } => self.run_snippet(index, enter),
            snippet_list::Event::New => {
                if let Some(shell) = &mut self.ui {
                    shell.open_new_snippet();
                }
                self.redraw();
            }
            snippet_list::Event::Edit(index) => {
                let Some(snippet) = self.config.snippets.get(index).cloned() else {
                    return;
                };
                if let Some(shell) = &mut self.ui {
                    shell.open_edit_snippet(index, &snippet);
                }
                self.redraw();
            }
        }
    }

    /// Types a snippet into the focused pane. `enter` also presses Enter, which runs the
    /// line; without it the text waits at the prompt, as `docs/ui-brief.md` says.
    fn run_snippet(&mut self, index: usize, enter: bool) {
        let Some(text) = self
            .config
            .snippets
            .get(index)
            .map(|snippet| snippet.text.clone())
        else {
            return;
        };
        let Some(pane) = self.mux.as_ref().map(Mux::focused) else {
            return;
        };
        let Some(session) = self.sessions.get_mut(&pane) else {
            return;
        };
        // The snippet is input: the view goes back to the newest line first.
        session.scroll_to_bottom();
        if let Err(message) = session.paste(&text) {
            eprintln!("pane {pane}: {message}");
        }
        if enter {
            if let Err(message) = session.key(Key::Enter, Mods::default()) {
                eprintln!("pane {pane}: {message}");
            }
        }
        self.walkthrough_note(WalkTag::SnippetRun);
        self.redraw();
    }

    /// Turns an older command profile into a snippet and removes the profile.
    fn migrate_profile(&mut self, index: usize, mut snippet: config::Snippet) {
        if index >= self.config.profiles.len() || self.config.profiles[index].ssh.is_some() {
            return;
        }
        let base = snippet.name.clone();
        let mut suffix = 2;
        while self
            .config
            .snippets
            .iter()
            .any(|existing| existing.name == snippet.name)
        {
            snippet.name = format!("{base}-{suffix}");
            suffix += 1;
        }
        self.config.profiles.remove(index);
        self.config.snippets.push(snippet);
        let saved = self.save_config();
        self.refresh_look(false);
        self.relayout();
        if saved {
            self.notify_info(strings::SNIPPET_SAVED);
        }
        self.redraw();
    }

    /// Writes the snippet popup's snippet into the config, at its place or at the end, and
    /// then into the file.
    fn save_snippet(&mut self, editing: Option<usize>, snippet: config::Snippet) {
        let taken = self
            .config
            .snippets
            .iter()
            .enumerate()
            .any(|(index, existing)| existing.name == snippet.name && Some(index) != editing);
        if taken {
            eprintln!("snippets: {} already names a snippet", snippet.name);
            return;
        }
        if let Some(key) = snippet.key.as_deref() {
            if let Some(why) = config::snippet_key_conflict(
                &self.config.keys,
                &self.config.snippets,
                editing,
                &snippet.pins,
                key,
            ) {
                eprintln!(
                    "snippets: {} asks for a chord that conflicts: {why}",
                    snippet.name
                );
                return;
            }
        }
        match editing {
            Some(index) if index < self.config.snippets.len() => {
                self.config.snippets[index] = snippet;
            }
            Some(_) => return,
            None => self.config.snippets.push(snippet),
        }
        if self.save_config() {
            self.notify_info(strings::SNIPPET_SAVED);
        }
        self.walkthrough_note(WalkTag::SnippetSaved);
        self.redraw();
    }

    /// The profile a tab was opened with, by name. Every pane of the tab is asked, because
    /// a split moves the tab's focus to a pane the profile did not open.
    fn profile_of(&self, tab: &crate::mux::Tab) -> Option<&str> {
        Self::profile_in(tab, &self.tab_profiles)
    }

    fn profile_in<'a>(
        tab: &crate::mux::Tab,
        tab_profiles: &'a HashMap<PaneId, String>,
    ) -> Option<&'a str> {
        tab.panes()
            .iter()
            .find_map(|pane| tab_profiles.get(pane).map(String::as_str))
    }

    /// The profile the focused tab was opened with, if it was opened with one: the snippet
    /// list calls it the active profile.
    fn active_profile(&self) -> Option<&str> {
        let mux = self.mux.as_ref()?;
        self.profile_of(mux.tabs().get(mux.active())?)
    }

    /// The SSH profile a pane was opened with, by name, when it has one. A custom profile
    /// starts a command, whose end is its own business; an SSH profile is a connection,
    /// which can be lost and started again.
    fn ssh_profile(&self, pane: PaneId) -> Option<String> {
        let name = self.tab_profiles.get(&pane)?;
        let profile = self
            .config
            .profiles
            .iter()
            .find(|profile| profile.name == *name)?;
        profile.ssh.as_ref()?;
        Some(name.clone())
    }

    /// Starts a pane's profile again, in the pane it already has: the place, the size and
    /// the tab stay, and only the session under them is new.
    fn reconnect(&mut self, pane: PaneId) {
        let Some(name) = self.tab_profiles.get(&pane).cloned() else {
            return;
        };
        let Some(profile) = self
            .config
            .profiles
            .iter()
            .find(|profile| profile.name == name)
            .cloned()
        else {
            return;
        };
        let Some((program, args)) = profile.start(&self.config.profiles) else {
            return;
        };
        let env = self.profile_env(&profile);
        if let Some(mut session) = self.sessions.remove(&pane) {
            session.close();
        }
        self.dead.remove(&pane);
        let rect = self.pane_area();
        if let Err(message) = self.start_session_with(pane, rect, &program, &args, &env) {
            eprintln!("{message}");
        }
        self.relayout();
    }

    /// Does what a press on the sidebar answered.
    fn handle_sidebar(&mut self, event: sidebar::Event) {
        match event {
            sidebar::Event::Profile { index, new_tab } => {
                self.walkthrough_note(WalkTag::ProfileOpened);
                self.new_tab_with_profile(index, new_tab)
            }
            sidebar::Event::NewProfile => {
                self.walkthrough_note(WalkTag::NewProfile);
                if let Some(shell) = &mut self.ui {
                    shell.open_new_profile();
                }
                self.redraw();
            }
            sidebar::Event::Settings => {
                if let Some(shell) = &mut self.ui {
                    shell.toggle_settings();
                }
                self.redraw();
            }
            sidebar::Event::ProfileMenu { index, at } => {
                self.walkthrough_note(WalkTag::ProfileMenu);
                if let Some(shell) = &mut self.ui {
                    shell.open_profile_menu(index, at);
                }
                self.redraw();
            }
            sidebar::Event::Snippets { at } => {
                if let Some(shell) = &mut self.ui {
                    shell.toggle_snippet_list(at);
                }
                self.redraw();
            }
        }
    }

    /// Does what a profile's own menu answered.
    fn handle_profile_menu(&mut self, item: profile_menu::Item) {
        match item {
            profile_menu::Item::Edit(index) => {
                let Some(profile) = self.config.profiles.get(index).cloned() else {
                    return;
                };
                if let Some(shell) = &mut self.ui {
                    shell.open_edit_profile(index, &profile);
                }
                self.redraw();
            }
            profile_menu::Item::Delete(index) => {
                if index < self.config.profiles.len() {
                    let name = self.config.profiles.remove(index).name;
                    // The snippets that name it are not touched. Their pin is now a name no
                    // profile has, so they show `(gone)` until it is made again.
                    eprintln!("profiles: removed {name}");
                    let saved = self.save_config();
                    self.refresh_look(false);
                    self.relayout();
                    if saved {
                        self.notify_info(strings::PROFILE_DELETED);
                    }
                }
                self.redraw();
            }
        }
    }

    /// Writes the popup's profile into the config, at its place or at the end, and then
    /// into the file.
    fn save_profile(&mut self, editing: Option<usize>, profile: config::Profile) {
        // The name is the profile's id, so it is unique: a hop names a profile by it.
        let taken = self
            .config
            .profiles
            .iter()
            .enumerate()
            .any(|(index, existing)| existing.name == profile.name && Some(index) != editing);
        if taken {
            eprintln!("profiles: {} already names a profile", profile.name);
            return;
        }
        match editing {
            Some(index) if index < self.config.profiles.len() => {
                // A snippet's pin is the profile's name, so a rename carries the pins with
                // it: the snippets stay bound to their host under its new name.
                let old = self.config.profiles[index].name.clone();
                if old != profile.name {
                    for snippet in &mut self.config.snippets {
                        for pin in &mut snippet.pins {
                            if *pin == old {
                                *pin = profile.name.clone();
                            }
                        }
                        snippet.pins.sort();
                        snippet.pins.dedup();
                    }
                }
                self.config.profiles[index] = profile;
            }
            Some(_) => return,
            None => self.config.profiles.push(profile),
        }
        let saved = self.save_config();
        self.refresh_look(false);
        self.relayout();
        if saved {
            self.notify_info(strings::PROFILE_SAVED);
        }
        self.redraw();
    }

    /// Puts one setting from the panel into the config, does what it touches, and writes
    /// the file.
    fn apply_setting(&mut self, change: settings::Change) {
        let mut snippet_dropped = false;
        match change {
            settings::Change::Theme(name) => {
                let dir = self.config_dir();
                match crate::theme::Theme::load(&name, &dir) {
                    Ok(theme) => {
                        self.config.theme_name = name;
                        self.config.theme = theme;
                        self.refresh_look(true);
                    }
                    Err(message) => {
                        eprintln!("settings: {message}");
                        return;
                    }
                }
            }
            settings::Change::FontFamily(family) => {
                let old = self.config.font_family.clone();
                self.config.font_family = family;
                // A family that does not build leaves the file and the window on the old
                // one, exactly as a size that does not build does.
                if !self.refresh_look(false) {
                    self.config.font_family = old;
                }
            }
            settings::Change::FontSize(size) => {
                let old = self.config.font_size;
                self.config.font_size = size;
                // A font that does not build leaves the file and the window on the old one.
                if !self.refresh_look(false) {
                    self.config.font_size = old;
                }
            }
            settings::Change::FontWeight(weight) => {
                let old = self.config.font_weight;
                self.config.font_weight = weight;
                // A weight that does not build leaves the file and the window on the old
                // one, as a family and a size do.
                if !self.refresh_look(false) {
                    self.config.font_weight = old;
                }
            }
            settings::Change::BoldWeight(weight) => {
                let old = self.config.font_bold_weight;
                self.config.font_bold_weight = weight;
                if !self.refresh_look(false) {
                    self.config.font_bold_weight = old;
                }
            }
            settings::Change::Scrollback(lines) => self.config.scrollback = lines,
            settings::Change::ExportDir(dir) => self.config.export_dir = dir,
            settings::Change::ExportDirChoose => {
                self.choose_export_dir();
                return;
            }
            settings::Change::ExportDirClear => self.config.export_dir.clear(),
            settings::Change::CursorStyle(style) => self.config.cursor_style = style,
            settings::Change::CursorBlink(on) => {
                self.config.cursor_blink = on;
                self.reset_blink();
            }
            settings::Change::LinkKey(key) => self.config.link_key = key,
            settings::Change::DiskMounts(mounts) => {
                self.config.disk_mounts = mounts.clone();
                self.sampler.set_mounts(mounts);
            }
            settings::Change::Language(code) => self.config.language = code,
            settings::Change::Margin(value) => {
                let old = self.config.margin;
                self.config.margin = value;
                // The margin moves the grid, so the cells are counted again.
                if !self.apply_font() {
                    self.config.margin = old;
                }
            }
            settings::Change::StatusBar(on) => self.config.status_bar = on,
            settings::Change::Logo(on) => self.config.logo = on,
            settings::Change::TabNumbers(on) => self.config.tab_numbers = on,
            settings::Change::CloseProfileTabs(on) => self.config.close_profile_tabs = on,
            settings::Change::RestoreSession(on) => {
                self.config.restore_session = on;
                if !on {
                    self.keep_broken_session = false;
                    self.remove_session_file();
                }
            }
            settings::Change::OnboardingAgain => {
                if self.walkthrough.is_some() {
                    self.close_walkthrough();
                }
                self.start_walkthrough(false);
                return;
            }
            settings::Change::Status(status) => self.config.status = status,
            settings::Change::StatusStyle(style) => self.config.status_style = style,
            settings::Change::SnippetDropped(index) => {
                if index < self.config.snippets.len() {
                    self.config.snippets.remove(index);
                    snippet_dropped = true;
                }
            }
            settings::Change::SnippetNew => {
                if let Some(shell) = &mut self.ui {
                    shell.open_new_snippet();
                }
            }
            settings::Change::SnippetEdit(index) => {
                let Some(snippet) = self.config.snippets.get(index).cloned() else {
                    return;
                };
                if let Some(shell) = &mut self.ui {
                    shell.open_edit_snippet(index, &snippet);
                }
            }
        }
        let saved = self.save_config();
        self.fit_grid();
        self.relayout();
        if saved && snippet_dropped {
            self.notify_info(strings::SNIPPET_DELETED);
        }
        self.redraw();
    }

    /// Opens the system directory chooser for the export directory, off the event loop.
    fn choose_export_dir(&mut self) {
        let proxy = self.proxy.clone();
        let spawned = std::thread::Builder::new()
            .name("export-dir".to_string())
            .spawn(move || {
                let output = std::process::Command::new("zenity")
                    .args(["--file-selection", "--directory"])
                    .output()
                    .or_else(|_| {
                        std::process::Command::new("kdialog")
                            .args(["--getexistingdirectory", "."])
                            .output()
                    });
                match output {
                    Ok(output) if output.status.success() => {
                        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                        if !path.is_empty() {
                            let _ = proxy.send_event(Wake::ExportDir(Some(path)));
                        }
                    }
                    Ok(_) => {}
                    Err(err) => eprintln!("export: no directory chooser: {err}"),
                }
            });
        if let Err(err) = spawned {
            eprintln!("export: cannot start the directory chooser: {err}");
        }
    }

    /// Writes the config over its file. A file that cannot be written says so in the
    /// snackbar and the window keeps the change it already has.
    fn save_config(&mut self) -> bool {
        // Every walkthrough change stays in the in-memory demo config.
        if self.walkthrough.is_some() {
            return true;
        }
        let Some(path) = self.config_path.clone() else {
            return true;
        };
        if let Err(message) = self.config.save(&path) {
            eprintln!("config: {message}");
            self.notify_error(format!("{} {message}", strings::CONFIG_SAVE_FAILED));
            return false;
        }
        true
    }

    /// Gives `action` the chord the settings panel caught, unless another action answers
    /// it already: then the panel says which one does, and the chord stays where it was.
    fn catch_chord(&mut self, action: Action, chord: Chord) {
        let text = chord.text();
        let refused = self
            .config
            .keys
            .holder(&text, action)
            .map(|other| format!("{text} is already {}", other.label()));
        if refused.is_none() {
            self.config.keys.set(action, text);
            self.save_config();
        }
        if let Some(shell) = &mut self.ui {
            shell.stop_listening(refused);
        }
        self.redraw();
    }

    /// Gives the snippet popup the chord the window caught, unless a window action or
    /// another snippet answers it: then the popup says which one does.
    fn catch_snippet_chord(&mut self, chord: Chord) {
        let text = chord.text();
        let editing = self.ui.as_ref().and_then(Shell::snippet_editing);
        let pins = self
            .ui
            .as_ref()
            .map(Shell::snippet_pins)
            .unwrap_or_default();
        let taken = config::snippet_key_conflict(
            &self.config.keys,
            &self.config.snippets,
            editing,
            &pins,
            &text,
        );
        match taken {
            Some(why) => {
                if let Some(shell) = &mut self.ui {
                    shell.stop_listening(Some(why));
                }
            }
            None => {
                if let Some(shell) = &mut self.ui {
                    shell.set_snippet_key(text);
                }
            }
        }
        self.redraw();
    }

    /// Runs the thing a chord is bound to.
    fn run_action(&mut self, event_loop: &ActiveEventLoop, action: keys::Action) {
        self.latency.on_action(action.name());
        match action {
            keys::Action::NewTab => self.new_tab(),
            keys::Action::ClosePane => self.close_pane(event_loop),
            keys::Action::SplitHorizontal => self.split_side(Side::Right),
            keys::Action::SplitVertical => self.split_side(Side::Down),
            keys::Action::FocusLeft => self.focus_direction(Direction::Left),
            keys::Action::FocusRight => self.focus_direction(Direction::Right),
            keys::Action::FocusUp => self.focus_direction(Direction::Up),
            keys::Action::FocusDown => self.focus_direction(Direction::Down),
            keys::Action::Copy => self.copy_selection(),
            keys::Action::Paste => self.paste(),
            keys::Action::Sidebar => {
                let visible = self.sidebar.toggle();
                self.config.sidebar = visible;
                self.save_config();
                self.fit_grid();
                self.redraw();
            }
            keys::Action::Settings => {
                if let Some(shell) = &mut self.ui {
                    shell.toggle_settings();
                }
                self.redraw();
            }
            keys::Action::Palette => {
                if let Some(shell) = &mut self.ui {
                    shell.toggle_palette();
                }
                self.redraw();
            }
            keys::Action::SnippetGroup => {
                if let Some(shell) = &mut self.ui {
                    shell.toggle_snippet_palette();
                }
                self.redraw();
            }
        }
    }

    /// Runs the action the command palette chose.
    fn run_palette(&mut self, event_loop: &ActiveEventLoop, action: palette::Action) {
        match action {
            palette::Action::Key(action) => self.run_action(event_loop, action),
            palette::Action::NextTab => {
                if let Some(mux) = &mut self.mux {
                    mux.next_tab();
                }
                self.relayout();
            }
            palette::Action::PreviousTab => {
                if let Some(mux) = &mut self.mux {
                    mux.previous_tab();
                }
                self.relayout();
            }
            palette::Action::SelectTab(index) => {
                let changed = self.mux.as_mut().is_some_and(|mux| mux.select_tab(index));
                if changed {
                    self.relayout();
                }
            }
            palette::Action::CloseTab => {
                let Some(index) = self.mux.as_ref().map(Mux::active) else {
                    return;
                };
                self.close_tab(event_loop, index);
            }
            palette::Action::Split(side) => self.split_side(side),
            palette::Action::CopyPath => self.copy_path(),
            palette::Action::ExportFile => self.export(),
            palette::Action::ResizeLeft => self.resize(-0.05),
            palette::Action::ResizeRight => self.resize(0.05),
            palette::Action::ScrollBack => {
                let page = self.grid.1.saturating_sub(1).max(1) as isize;
                self.scroll_view(page);
            }
            palette::Action::ScrollForward => {
                let page = self.grid.1.saturating_sub(1).max(1) as isize;
                self.scroll_view(-page);
            }
            palette::Action::ScrollBottom => self.scroll_to_bottom(),
            palette::Action::OpenProfile(index) => self.new_tab_with_profile(index, false),
            palette::Action::EditProfile(index) => {
                self.handle_profile_menu(profile_menu::Item::Edit(index))
            }
            palette::Action::DeleteProfile(index) => {
                self.handle_profile_menu(profile_menu::Item::Delete(index))
            }
            palette::Action::NewProfile => self.handle_sidebar(sidebar::Event::NewProfile),
            palette::Action::NewSnippet => self.handle_snippets(snippet_list::Event::New),
            palette::Action::RunSnippet(index) => self.handle_snippets(snippet_list::Event::Run {
                index,
                enter: false,
            }),
            palette::Action::Theme(name) => self.apply_setting(settings::Change::Theme(name)),
        }
    }

    /// Does what the terminal's menu answered.
    fn handle_menu(&mut self, event_loop: &ActiveEventLoop, item: MenuItem) {
        match item {
            MenuItem::Copy => self.copy_selection(),
            MenuItem::Paste => self.paste(),
            MenuItem::CopyPath => self.copy_path(),
            MenuItem::Export => self.export(),
            MenuItem::Split(side) => self.split_side(side),
            MenuItem::NewTerminal => {
                self.walkthrough_note(WalkTag::TabOpened);
                self.new_tab();
            }
            MenuItem::NewProfile(index) => self.new_tab_with_profile(index, true),
            MenuItem::Close => self.close_pane(event_loop),
        }
    }

    /// Does what a press on the title bar answered.
    fn handle_bar(&mut self, event_loop: &ActiveEventLoop, action: BarAction) {
        match action {
            BarAction::FocusTab(index) => {
                let changed = self.mux.as_mut().is_some_and(|mux| mux.select_tab(index));
                if changed {
                    self.walkthrough_note(WalkTag::TabPicked);
                    self.relayout();
                }
            }
            BarAction::CloseTab(index) => {
                self.walkthrough_note(WalkTag::TabClosed);
                self.close_tab(event_loop, index);
            }
            BarAction::ReorderTab { from, to } => {
                if self
                    .mux
                    .as_mut()
                    .is_some_and(|mux| mux.reorder_tab(from, to))
                {
                    self.walkthrough_note(WalkTag::TabReordered);
                    self.relayout();
                }
            }
            BarAction::PinTab { index, pinned } => {
                if self
                    .mux
                    .as_mut()
                    .is_some_and(|mux| mux.set_pinned(index, pinned))
                {
                    self.walkthrough_note(WalkTag::TabMenu);
                    self.relayout();
                }
            }
            BarAction::DuplicateTab(index) => {
                self.walkthrough_note(WalkTag::TabMenu);
                self.duplicate_tab(index);
            }
            BarAction::RenameTab { index, name } => {
                if self
                    .mux
                    .as_mut()
                    .is_some_and(|mux| mux.rename_tab(index, name))
                {
                    self.walkthrough_note(WalkTag::TabMenu);
                    self.redraw();
                }
            }
            BarAction::NewTab => {
                self.walkthrough_note(WalkTag::TabOpened);
                self.new_tab();
            }
            BarAction::Settings => {
                if let Some(shell) = &mut self.ui {
                    shell.toggle_settings();
                }
                self.redraw();
            }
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

    /// Copies the tab at `index` with its split layout, profiles and custom name. Each
    /// new pane gets a fresh session, and the copy becomes the active tab.
    fn duplicate_tab(&mut self, index: usize) {
        let Some(old_panes) = self
            .mux
            .as_ref()
            .and_then(|mux| mux.tabs().get(index))
            .map(|tab| tab.panes())
        else {
            return;
        };
        let profiles: Vec<Option<String>> = old_panes
            .iter()
            .map(|pane| self.tab_profiles.get(pane).cloned())
            .collect();
        let Some(new_index) = self.mux.as_mut().and_then(|mux| mux.duplicate_tab(index)) else {
            return;
        };
        let Some((panes, rects)) = self.mux.as_ref().map(|mux| {
            let tab = &mux.tabs()[new_index];
            (tab.panes(), tab.rects(self.pane_area()))
        }) else {
            return;
        };
        for ((pane, (_, rect)), profile) in panes.into_iter().zip(rects).zip(profiles) {
            self.start_pane_profile(pane, rect, profile.as_deref());
        }
        self.relayout();
    }

    /// Starts a duplicated pane in the profile it came from, or in the plain shell when
    /// the profile has no start command or no longer exists.
    fn start_pane_profile(&mut self, pane: PaneId, rect: Rect, profile: Option<&str>) {
        let mut profile_name = None;
        let (program, args, env) = if let Some(profile) = profile.and_then(|name| {
            self.config
                .profiles
                .iter()
                .find(|profile| profile.name == name)
                .cloned()
        }) {
            let env = self.profile_env(&profile);
            match profile.start(&self.config.profiles) {
                Some((program, args)) => {
                    profile_name = Some(profile.name);
                    (program, args, env)
                }
                None => {
                    eprintln!("profile {}: nothing to start", profile.name);
                    (self.shell.clone(), Vec::new(), Vec::new())
                }
            }
        } else {
            (self.shell.clone(), Vec::new(), Vec::new())
        };
        if let Some(name) = profile_name {
            self.tab_profiles.insert(pane, name);
        }
        if let Err(message) = self.start_session_with(pane, rect, &program, &args, &env) {
            eprintln!("pane {pane}: {message}");
            self.tab_profiles.remove(&pane);
        }
    }

    /// Restores one saved pane: its profile or shell, its working directory for a plain
    /// shell, and its scrollback above the new child's output.
    fn restore_pane(&mut self, pane: PaneId, rect: Rect, state: PaneState) {
        let mut profile_name = None;
        let mut cwd = None;
        let (program, args, env) = if let Some(name) = state.profile.as_deref() {
            if let Some(profile) = self
                .config
                .profiles
                .iter()
                .find(|profile| profile.name == name)
                .cloned()
            {
                let env = self.profile_env(&profile);
                match profile.start(&self.config.profiles) {
                    Some((program, args)) => {
                        profile_name = Some(profile.name);
                        (program, args, env)
                    }
                    None => {
                        eprintln!("profile {name}: nothing to start");
                        (self.shell.clone(), Vec::new(), Vec::new())
                    }
                }
            } else {
                eprintln!("session: profile '{name}' no longer exists; starting a plain shell");
                (self.shell.clone(), Vec::new(), Vec::new())
            }
        } else {
            cwd = state
                .cwd
                .as_deref()
                .map(Path::new)
                .filter(|path| path.is_dir() && std::fs::read_dir(path).is_ok())
                .map(Path::to_path_buf);
            (self.shell.clone(), Vec::new(), Vec::new())
        };
        if let Some(name) = profile_name {
            self.tab_profiles.insert(pane, name);
        }
        if let Err(message) =
            self.start_session_in(pane, rect, &program, &args, &env, cwd.as_deref())
        {
            eprintln!("pane {pane}: {message}");
            self.tab_profiles.remove(&pane);
            return;
        }
        if let Some(session) = self.sessions.get_mut(&pane) {
            session.restore_history(&state.scrollback);
        }
    }

    /// The session file beside the config file.
    fn session_path(&self) -> Option<PathBuf> {
        self.config_path
            .as_ref()
            .map(|path| path.with_file_name("session.toml"))
    }

    fn remove_session_file(&self) {
        // The walkthrough never removes the user's session file.
        if self.walkthrough.is_some() {
            return;
        }
        let Some(path) = self.session_path() else {
            return;
        };
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => eprintln!("session: cannot remove {}: {err}", path.display()),
        }
    }

    /// Writes the open window to the session file, or removes it when the last pane was
    /// closed on purpose. Nothing is written when the restore switch is off.
    fn save_session(&self) {
        // During the walkthrough the session file holds the snapshot's real tabs, never
        // the demo tabs.
        if let Some(active) = &self.walkthrough {
            self.save_snapshot_session(active);
            return;
        }
        save_session_file(
            &self.session_path(),
            self.config.restore_session,
            self.session_cleared,
            self.keep_broken_session,
            self.mux.as_ref(),
            &self.sessions,
            &self.tab_profiles,
        );
    }

    /// Closes a tab and every pane in it. The window closes with the last pane of the
    /// last tab, the same as a closed pane does. A pinned tab stays open.
    fn close_tab(&mut self, event_loop: &ActiveEventLoop, index: usize) {
        if self
            .mux
            .as_ref()
            .is_some_and(|mux| mux.tab_is_pinned(index))
        {
            return;
        }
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
            self.dead.remove(&pane);
            self.tab_profiles.remove(&pane);
            let Some(outcome) = self.mux.as_mut().and_then(|mux| mux.close_pane(pane)) else {
                continue;
            };
            match close_plan(outcome, pane, self.walkthrough.is_some()) {
                // A demo tab that ends does not close the window during the walkthrough.
                ClosePlan::Restart(pane) => {
                    self.restart_demo_pane(pane);
                    return;
                }
                ClosePlan::ExitWindow => {
                    self.session_cleared = true;
                    event_loop.exit();
                    return;
                }
                ClosePlan::Removed => {}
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

    /// The link under the pointer, when the pointer is on a cell that holds one.
    fn link_at_pointer(&self) -> Option<String> {
        let point = self.cell_at(self.pointer.0, self.pointer.1)?;
        let pane = self.pane_at(self.pointer.0, self.pointer.1)?;
        let mux = self.mux.as_ref()?;
        let rect = mux
            .active_tab()
            .rects(self.pane_area())
            .into_iter()
            .find(|(candidate, _)| *candidate == pane)?
            .1;
        let row = point.row.checked_sub(rect.y as usize)?;
        let col = point.col.checked_sub(rect.x as usize)?;
        self.sessions.get(&pane)?.link_at(row, col)
    }

    /// Remembers where the pointer is and puts the resize cursor on an edge, or the hand
    /// over a link. Called for every move, so the cursor follows the strips exactly.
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
        let over_link = edge.is_none() && self.link_at_pointer().is_some();
        if edge == self.edge && over_link == self.over_link {
            return;
        }
        self.edge = edge;
        self.over_link = over_link;
        let cursor = match edge {
            Some(edge) => chrome::Edge::cursor(edge),
            None if over_link => winit::window::CursorIcon::Pointer,
            None => winit::window::CursorIcon::Default,
        };
        window.set_cursor(cursor);
    }

    /// A press or a release on the grid: a left press starts a selection, its release
    /// ends the drag, and a right press opens the terminal's menu there.
    fn on_mouse(&mut self, state: ElementState, button: MouseButton) {
        // A press on the settings panel is the panel's, not the grid's: the panel is drawn
        // over the grid's right side, and egui does not use a press that lands on none of
        // its widgets. A left release always ends a drag, even on the scrim or a panel.
        let at = egui::pos2(
            (self.pointer.0 / self.scale) as f32,
            (self.pointer.1 / self.scale) as f32,
        );
        let blocked = self.ui.as_ref().is_some_and(|shell| {
            (shell.walkthrough_open() && !shell.walkthrough_allows_terminal_at(at))
                || shell.notice_open()
                || shell.settings_covers(at)
        });
        if mouse_before_grid(&mut self.pointer_down, state, button, blocked) {
            return;
        }
        // A press on a pane whose connection was lost is the input that starts it again.
        if state == ElementState::Pressed && self.cell_at(self.pointer.0, self.pointer.1).is_some()
        {
            if let Some(pane) = self.mux.as_ref().map(Mux::focused) {
                if self.dead.contains(&pane) {
                    self.reconnect(pane);
                    return;
                }
            }
        }
        match (state, button) {
            (ElementState::Pressed, MouseButton::Left) => {
                self.reset_blink();
                if let Some(url) = self.link_at_pointer() {
                    let ctrl = self.mods.control_key();
                    let shift = self.mods.shift_key();
                    let alt = self.mods.alt_key();
                    if config::link_key_matches(&self.config.link_key, ctrl, shift, alt) {
                        if let Err(message) = crate::links::open(&url) {
                            eprintln!("{message}");
                        }
                        return;
                    }
                }
                self.pointer_down = true;
                // A press on a pane gives it the focus, before the press selects in it.
                self.focus_pane_at(self.pointer.0, self.pointer.1);
                // Only a line with text starts a selection: the empty part of the screen
                // below the last line holds nothing to select.
                let screen = self.compose();
                let first_line = self.visible_first_line();
                self.selection = self
                    .cell_at(self.pointer.0, self.pointer.1)
                    .filter(|point| {
                        screen
                            .get(point.row)
                            .is_some_and(|line| Self::text_end(line).is_some())
                    })
                    .map(|point| {
                        let point = CellPoint {
                            row: point.row + first_line,
                            col: point.col,
                        };
                        Selection {
                            anchor: point,
                            head: point,
                        }
                    });
                self.redraw();
            }
            (ElementState::Pressed, MouseButton::Right) => {
                if self.cell_at(self.pointer.0, self.pointer.1).is_none() {
                    return;
                }
                let at = egui::pos2(
                    (self.pointer.0 / self.scale) as f32,
                    (self.pointer.1 / self.scale) as f32,
                );
                if let Some(shell) = &mut self.ui {
                    shell.open_terminal_menu(at);
                }
                self.redraw();
            }
            _ => {}
        }
    }

    /// A wheel over the grid scrolls the focused pane's scrollback. The shell reads the
    /// wheel over its own parts: the tab strip, the sidebar and the settings panel.
    fn on_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        let at = egui::pos2(
            (self.pointer.0 / self.scale) as f32,
            (self.pointer.1 / self.scale) as f32,
        );
        if self.ui.as_ref().is_some_and(|shell| {
            shell.walkthrough_open() && !shell.walkthrough_allows_terminal_at(at)
        }) {
            return;
        }
        if self.ui.as_ref().is_some_and(Shell::notice_open)
            || self.cell_at(self.pointer.0, self.pointer.1).is_none()
        {
            return;
        }
        let rows = match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
            winit::event::MouseScrollDelta::PixelDelta(pos) => {
                (pos.y / f64::from(self.cell.height.max(1))) as f32
            }
        };
        // One notch of a wheel is three lines: one line at a time reads as a stuck view.
        const WHEEL_ROWS: f32 = 3.0;
        // A wheel that arrives in small steps is added up, so a trackpad scrolls too.
        self.wheel += rows * WHEEL_ROWS;
        let whole = self.wheel.trunc();
        if whole == 0.0 {
            return;
        }
        self.wheel -= whole;
        let Some(pane) = self.mux.as_ref().map(Mux::focused) else {
            return;
        };
        if let Some(session) = self.sessions.get_mut(&pane) {
            // A wheel up goes back into the scrollback.
            session.scroll_by(whole as isize);
        }
        self.walkthrough_note(WalkTag::TerminalScrolled);
        self.redraw();
    }

    /// Moves the focused pane's view over the scrollback by `rows`: positive goes back
    /// into the scrollback, negative towards the newest line.
    fn scroll_view(&mut self, rows: isize) {
        let Some(pane) = self.mux.as_ref().map(Mux::focused) else {
            return;
        };
        if let Some(session) = self.sessions.get_mut(&pane) {
            session.scroll_by(rows);
        }
        self.walkthrough_note(WalkTag::TerminalScrolled);
        self.redraw();
    }

    /// Puts the focused pane's view back on the newest line.
    fn scroll_to_bottom(&mut self) {
        let Some(pane) = self.mux.as_ref().map(Mux::focused) else {
            return;
        };
        if let Some(session) = self.sessions.get_mut(&pane) {
            session.scroll_to_bottom();
        }
        self.redraw();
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

    /// Reads pty output that is already waiting and reports whether anything changed.
    fn poll_sessions(&mut self) -> bool {
        self.poll_real_sessions();
        let mut changed = false;
        for session in self.sessions.values_mut() {
            changed |= session.poll();
        }
        changed
    }

    /// Reads pty output that is already waiting before the first frame is built. The
    /// shell can print while the renderer starts; without this poll the queued redraw
    /// event can run before the queued output wake and draw an empty first frame.
    fn poll_before_first_frame(&mut self) {
        if self.poll_sessions() {
            self.latency.on_startup_echo();
            self.latency.on_echo();
            self.reset_blink();
        }
    }

    fn draw(&mut self) {
        if !self.first_frame_polled {
            self.first_frame_polled = true;
            self.poll_before_first_frame();
        }
        let Some(mut renderer) = self.renderer.take() else {
            return;
        };
        let started = std::time::Instant::now();
        // The shell runs first: this frame's bar is decided before the frame is recorded,
        // and the click it answers is acted on once the frame is out.
        let mut shell = self.ui.take();
        let stats_generation = self.sampler.generation();
        // Copy is offered only for a range: a press on one cell selects nothing.
        let menu = context_menu::Menu {
            can_copy: self
                .selection
                .is_some_and(|selection| selection.anchor != selection.head),
            profiles: &self.config.profiles,
        };
        // The tabs are read before the sidebar, because an unfolded panel moves the grid
        // in the frame it is switched to.
        let tabs = self.tabs();
        // The rail's tiles: one per profile the config names. This machine is the tab
        // bar's own "+", so it keeps no tile of its own.
        let rows: Vec<sidebar::Row<'_>> = self
            .config
            .profiles
            .iter()
            .map(|profile| sidebar::Row {
                name: &profile.name,
                icon: icons::Icon::named(&profile.icon).unwrap_or(icons::Icon::FALLBACK),
                colour: profile.colour.unwrap_or(self.view_theme.ui.surface_2),
            })
            .collect();
        let profile = self.mux.as_ref().and_then(|mux| {
            let tab = mux.tabs().get(mux.active())?;
            Self::profile_in(tab, &self.tab_profiles)
        });
        if let (Some(shell), Some(window)) = (shell.as_mut(), self.window.as_ref()) {
            let progress = self
                .mux
                .as_ref()
                .and_then(|mux| self.sessions.get(&mux.focused()))
                .map(Session::progress)
                .unwrap_or(Progress::None);
            // How far the focused pane's view sits above the newest line, so the band can
            // say that the newest line is not on screen.
            let scroll = self
                .mux
                .as_ref()
                .and_then(|mux| self.sessions.get(&mux.focused()))
                .map(Session::scroll_rows)
                .filter(|rows| *rows > 0);
            let focus = self.focus_marker();
            if let Some(chosen) = shell.run(
                window,
                &self.config,
                &self.view_theme,
                &tabs,
                self.sampler.current(),
                stats_generation,
                progress,
                scroll,
                focus,
                &menu,
                &mut self.sidebar,
                &rows,
                profile,
            ) {
                self.pending = Some(chosen);
            }
        }
        self.fit_grid();
        let show_cursor = !self.config.cursor_blink || self.blink_on;
        self.compose_into(self.config.cursor_style, show_cursor);
        let mut screen = std::mem::take(&mut self.screen);
        self.paint_selection(&mut screen);
        let bar = self.bar_px();
        let status = self.status_px();
        // The feedback request has to leave before the commit does, so it goes first.
        if let Some(present) = &mut self.present {
            present.request();
        }
        // Tell the desk a frame is on its way. On Wayland this asks for a frame callback,
        // and winit paces the next redraw to it: one frame per refresh, at the newest size,
        // instead of a frame for every size the pointer passed through. The latency probe
        // reads presentation feedback on the same Wayland connection, so while it is on
        // the probe leaves the frame-callback pacing off: winit would otherwise wait for a
        // callback the probe has already read on its own queue until the next input event.
        if !self.latency.uses_present() {
            if let Some(window) = &self.window {
                window.pre_present_notify();
            }
        }
        let margin = self.margin_px();
        let left = self.grid_left_px();
        let rendered = {
            let latency = &mut self.latency;
            let mut drawn = || latency.on_drawn();
            renderer.render_marked(
                &screen,
                bar,
                status,
                left,
                margin,
                shell.as_mut(),
                &mut drawn,
            )
        };
        self.screen = screen;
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
        // The settings panel's font list is loaded after the first frame is out: the
        // window shows the bar, rail, status band and grid before the database walk.
        if !self.families_loaded {
            if let (Some(shell), Some(renderer)) = (self.ui.as_mut(), self.renderer.as_ref()) {
                shell.load_families(renderer.font_database());
            }
            self.families_loaded = true;
        }
        // Read the machine's numbers after the frame is out, so the small /proc reads
        // never sit between a key's echo and the frame that shows it.
        self.sampler.stats();
        let stats_changed = self.sampler.generation() != stats_generation;
        // A bar that is animating, or a hover that moved, asks for the next frame.
        let animating = shell.as_ref().is_some_and(|shell| shell.wants_repaint());
        self.ui = shell;
        if more || animating || stats_changed {
            if self.frame_timing || self.resize_log {
                eprintln!("again: atlas {more}, bar {animating}");
            }
            self.redraw();
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // Save while the sessions still hold their working directories and history.
        if self.window.is_some() {
            self.save_session();
        }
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
        // Restore the saved window when the switch is on, or start a fresh one. All
        // sessions start before the renderer and font databases are built, so children
        // get their ptys and output at once. A broken file starts fresh and leaves a
        // notice with a choice: delete it, or keep it without saving over it on exit.
        let mut broken_session = None;
        let restored = if self.config.restore_session {
            self.session_path()
                .and_then(|path| match WindowState::load(&path) {
                    Ok(Some(state)) => match state.into_restored() {
                        Some(restored) => Some(restored),
                        None => {
                            broken_session =
                                Some(format!("{} is not a valid layout", path.display()));
                            None
                        }
                    },
                    Ok(None) => None,
                    Err(message) => {
                        broken_session = Some(message);
                        None
                    }
                })
        } else {
            self.remove_session_file();
            None
        };
        if let Some(message) = &broken_session {
            eprintln!("session: {message}; starting fresh");
            self.keep_broken_session = true;
        }
        if let Some(restored) = restored {
            let mut panes = restored.panes;
            let tabs = restored.mux.tabs().len();
            self.mux = Some(restored.mux);
            let area = self.pane_area();
            let mut starts = Vec::new();
            if let Some(mux) = self.mux.as_ref() {
                for tab in mux.tabs() {
                    for (pane, rect) in tab.rects(area) {
                        starts.push((pane, rect, panes.remove(&pane).unwrap_or_default()));
                    }
                }
            }
            eprintln!("session: restored {tabs} tab(s)");
            for (pane, rect, state) in starts {
                self.restore_pane(pane, rect, state);
            }
        } else {
            let mux = Mux::new(0);
            let first = mux.focused();
            self.mux = Some(mux);
            let rect = self.pane_area();
            if let Err(message) = self.start_session(first, rect) {
                eprintln!("{message}");
                event_loop.exit();
                return;
            }
        }
        let renderer = match start_renderer(
            &window,
            self.view_theme.terminal.background,
            font_pixels(self.view_font_size, self.scale),
            &self.view_font,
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
            font_pixels(self.view_font_size, self.scale),
            self.view_font_size,
            self.view_font.family,
            self.grid.0,
            self.grid.1
        );
        // The name in the config is a wish; this is the face on the screen. Saying so
        // once is the difference between "the font did not apply" and "that family is
        // not installed".
        let face = renderer.font_name();
        if !self.view_font.family.trim().is_empty() && !same_family(face, &self.view_font.family) {
            eprintln!(
                "config: the family '{}' is not installed, so '{face}' is drawn instead",
                self.view_font.family
            );
        }
        // Which cut bold text gets: the family's own, or the normal face thickened.
        match renderer.bold_face() {
            Some(bold) => eprintln!("config: bold text draws '{bold}'"),
            None => eprintln!(
                "config: '{}' has no bold cut, so bold text thickens the normal face",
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
            &self.view_font.family,
            renderer.font_database(),
        );
        // A Wayland desktop shows its own window menu, with its own actions, and it is
        // the one a right press should bring.
        shell.set_system_menu(system_menu_available(&window));
        if let Some(message) = broken_session {
            shell.open_session_notice(message);
        }
        self.walkthrough_at_start = self.config.onboarding;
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
            let wants_present =
                self.latency.uses_present() || (self.resize_log && !self.latency.is_on());
            self.present = if wants_present {
                window.wayland_surface().and_then(Present::new)
            } else {
                None
            };
            match &self.present {
                Some(present) => eprintln!(
                    "latency: presentation feedback on (clock {:?})",
                    present.clock()
                ),
                None if self.latency.is_on() && !self.latency.uses_present() => {
                    eprintln!("latency: presentation feedback off (action-only run)")
                }
                None => eprintln!("latency: no presentation feedback from this compositor"),
            }
        }
        self.window = Some(window);
        // The first session started at the initial cell size; give it the grid the
        // renderer's real font makes before the first frame.
        self.relayout();
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Wake) {
        match event {
            Wake::Config => {
                self.reload();
                return;
            }
            Wake::ExportDir(Some(dir)) => {
                self.config.export_dir = dir;
                self.save_config();
                self.redraw();
                return;
            }
            Wake::ExportDir(None) => return,
            Wake::Output => {}
        }
        let mut changed = self.poll_sessions();
        // A pane whose child has ended goes away, and the focus moves. When it was
        // the last pane of the last tab, the window closes.
        let mut ended: Vec<(PaneId, u32)> = Vec::new();
        for (pane, session) in self.sessions.iter_mut() {
            if let Some(code) = session.exit_code() {
                ended.push((*pane, code));
            }
        }
        for (pane, code) in ended {
            // An SSH pane is a connection, so it says where the connection went instead
            // of vanishing. A connection that was lost keeps the pane and starts again on
            // the next key; one that ended by itself (`exit`) closes the tab, unless the
            // setting says otherwise.
            let lost = code != 0;
            if keeps_pane(
                self.ssh_profile(pane).is_some(),
                lost,
                self.config.close_profile_tabs,
            ) {
                let refused = lost
                    && self
                        .sessions
                        .get(&pane)
                        .is_some_and(|session| crate::ssh::host_key_refused(&session.text()));
                if let Some(session) = self.sessions.get_mut(&pane) {
                    session.say(if refused {
                        crate::ui::strings::SESSION_HOST_KEY_REFUSED
                    } else if lost {
                        crate::ui::strings::SESSION_LOST
                    } else {
                        crate::ui::strings::SESSION_ENDED
                    });
                }
                self.dead.insert(pane);
                self.redraw();
                changed = true;
                continue;
            }
            self.dead.remove(&pane);
            if let Some(mut session) = self.sessions.remove(&pane) {
                session.close();
            }
            self.tab_profiles.remove(&pane);
            let outcome = self.mux.as_mut().and_then(|mux| mux.close_pane(pane));
            if let Some(outcome) = outcome {
                match close_plan(outcome, pane, self.walkthrough.is_some()) {
                    ClosePlan::Restart(pane) => self.restart_demo_pane(pane),
                    ClosePlan::ExitWindow => {
                        self.session_cleared = true;
                        event_loop.exit();
                        return;
                    }
                    ClosePlan::Removed => self.relayout(),
                }
            }
            changed = true;
        }
        if changed {
            self.latency.on_startup_echo();
            self.latency.on_echo();
            self.reset_blink();
            self.redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.config.cursor_blink && self.cursor_visible() {
            let now = Instant::now();
            if now >= self.blink_at {
                self.blink_on = !self.blink_on;
                self.blink_at = now + Duration::from_millis(530);
                self.redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.blink_at));
        } else {
            self.blink_on = true;
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // The shell sees the event first. What egui uses does not reach the terminal,
        // which is what a text field in the settings panel will need.
        // The edges are the window's own: they answer the pointer before the shell or
        // the terminal do, and a press on one is a resize and nothing else.
        match &event {
            WindowEvent::CursorMoved { position, .. } => {
                self.on_pointer(position.x, position.y);
                // A drag in the grid keeps the selection's other end under the pointer.
                if self.pointer_down {
                    self.extend_selection();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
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
                if self.walkthrough_at_start {
                    self.walkthrough_at_start = false;
                    self.start_walkthrough(true);
                }
                self.handle_ui(event_loop);
            }
            // The grid answers the pointer when egui did not use the press: a press and
            // a drag select text, and a right press opens the terminal's menu.
            WindowEvent::MouseInput { state, button, .. } if !consumed => {
                self.on_mouse(state, button)
            }
            WindowEvent::MouseWheel { delta, .. } if !consumed => self.on_wheel(delta),
            // Keys reach the app even when egui consumed them: typing routes keys to the
            // shell's fields, and Escape must still close a popup. `on_key` decides which
            // keys belong to the shell and which go to the terminal.
            WindowEvent::KeyboardInput { event, .. } => self.on_key(event_loop, &event),
            _ if consumed => self.redraw(),
            WindowEvent::Focused(focused) => {
                // The measuring driver sends no key until it sees this, and stops on
                // `false`: the fake-input protocol types into whatever has the focus.
                if self.latency.is_on() {
                    eprintln!("latency: focus {focused}");
                }
                // A window that loses the focus never hears the Ctrl key come up, so the
                // switcher goes away here instead of staying over the terminal.
                if !focused {
                    self.close_switcher();
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.mods = modifiers.state();
                // Letting Ctrl go ends the walk through the tabs: the lit tab stays.
                if !self.mods.control_key() {
                    self.close_switcher();
                }
            }
            WindowEvent::Resized(size) => self.on_resized(size.width, size.height),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.on_scale_changed(scale_factor);
            }
            _ => {}
        }
        // egui asked for a frame: a hover moved, or the wheel scrolled the tab strip.
        if self.ui.as_ref().is_some_and(|shell| shell.wants_repaint()) {
            self.redraw();
        }
    }
}

/// Builds the window's renderer on Vulkan first and falls back to GL, as ADR 0005
/// decided. Asking for one backend at a time keeps wgpu from loading the GL driver and
/// its LLVM stack on a Vulkan machine, which is several megabytes of shared pages.
fn start_renderer(
    window: &Arc<Window>,
    background: crate::colour::Colour,
    font_size: f32,
    fonts: &Fonts,
) -> Result<Renderer, String> {
    let mut errors = Vec::new();
    for backends in [wgpu::Backends::VULKAN, wgpu::Backends::GL] {
        match Renderer::new(window.clone(), backends, background, font_size, fonts) {
            Ok(renderer) => return Ok(renderer),
            Err(message) => errors.push(format!("{backends:?}: {message}")),
        }
    }
    Err(format!(
        "no usable graphics backend ({})",
        errors.join("; ")
    ))
}

/// What closing a pane asks the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClosePlan {
    /// The pane or tab went, or the close did nothing.
    Removed,
    /// The last demo pane stays in its tab and gets a fresh shell.
    Restart(PaneId),
    /// The last pane of the real window closed: exit the window.
    ExitWindow,
}

/// Uses the mux's answer to choose between removing a tab, restarting the last demo
/// pane in place, and closing the real window.
fn close_plan(outcome: Close, pane: PaneId, demo: bool) -> ClosePlan {
    match outcome {
        Close::Window if demo => ClosePlan::Restart(pane),
        Close::Window => ClosePlan::ExitWindow,
        Close::Pane(_) | Close::Tab(_) => ClosePlan::Removed,
    }
}

/// The pre-grid part of a mouse event: a left release always ends a drag, even when the
/// event lands on the walkthrough scrim or a panel and the grid then ignores it.
/// Answers whether the grid ignores the event.
fn mouse_before_grid(
    pointer_down: &mut bool,
    state: ElementState,
    button: MouseButton,
    blocked: bool,
) -> bool {
    if state == ElementState::Released && button == MouseButton::Left {
        *pointer_down = false;
    }
    blocked
}

/// Whether a pane whose shell ended keeps its place: a profile's connection always keeps
/// it when the connection was lost, and keeps it when it ended by itself while
/// `ui.close_profile_tabs` is false. A plain local shell still closes.
fn keeps_pane(profile: bool, lost: bool, close_at_end: bool) -> bool {
    profile && (lost || !close_at_end)
}

/// One cell of the grid, by its row and then its column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct CellPoint {
    row: usize,
    col: usize,
}

/// What the pointer selected: the cell the press landed on, and the cell under the
/// pointer now. The two may come in either order, so `bounds` puts them right. Rows are
/// physical line numbers, not screen rows, so the selection stays on its text when the
/// view scrolls over the scrollback.
#[derive(Debug, Clone, Copy)]
struct Selection {
    anchor: CellPoint,
    head: CellPoint,
}

impl Selection {
    /// The first and the last cell of the selection in the visible rows, for a view whose
    /// top row is physical line `first_line`. The part of the selection above or below the
    /// view is cut off; `None` when both ends are the same cell, the grid is empty, or
    /// nothing of the selection is on screen.
    fn bounds(&self, rows: usize, first_line: usize) -> Option<(CellPoint, CellPoint)> {
        if self.anchor == self.head || rows == 0 {
            return None;
        }
        let (start, end) = if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        };
        let first = first_line as i128;
        let start_row = start.row as i128 - first;
        let end_row = end.row as i128 - first;
        if end_row < 0 || start_row >= rows as i128 {
            return None;
        }
        let (start_row, start_col) = if start_row < 0 {
            (0, 0)
        } else {
            (start_row as usize, start.col)
        };
        let (end_row, end_col) = if end_row >= rows as i128 {
            (rows - 1, usize::MAX)
        } else {
            (end_row as usize, end.col)
        };
        if start_row > end_row {
            return None;
        }
        Some((
            CellPoint {
                row: start_row,
                col: start_col,
            },
            CellPoint {
                row: end_row,
                col: end_col,
            },
        ))
    }
}

/// The key a chord names, in the words the file and the panel use, or `None` when the
/// key cannot be part of a chord: a modifier alone, or a character no chord writes.
fn chord_key(key: &WinitKey) -> Option<String> {
    if let WinitKey::Named(named) = key {
        let name = match named {
            NamedKey::Enter => "Enter",
            NamedKey::Tab => "Tab",
            NamedKey::Space => "Space",
            NamedKey::Escape => "Escape",
            NamedKey::Backspace => "Backspace",
            NamedKey::Delete => "Delete",
            NamedKey::Insert => "Insert",
            NamedKey::Home => "Home",
            NamedKey::End => "End",
            NamedKey::PageUp => "PageUp",
            NamedKey::PageDown => "PageDown",
            NamedKey::ArrowUp => "Up",
            NamedKey::ArrowDown => "Down",
            NamedKey::ArrowLeft => "Left",
            NamedKey::ArrowRight => "Right",
            NamedKey::F1 => "F1",
            NamedKey::F2 => "F2",
            NamedKey::F3 => "F3",
            NamedKey::F4 => "F4",
            NamedKey::F5 => "F5",
            NamedKey::F6 => "F6",
            NamedKey::F7 => "F7",
            NamedKey::F8 => "F8",
            NamedKey::F9 => "F9",
            NamedKey::F10 => "F10",
            NamedKey::F11 => "F11",
            NamedKey::F12 => "F12",
            _ => return None,
        };
        return Some(name.to_string());
    }
    if let WinitKey::Character(text) = key {
        let mut chars = text.chars();
        let first = chars.next()?;
        if chars.next().is_none() && first.is_ascii_alphanumeric() {
            return Some(first.to_ascii_uppercase().to_string());
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::{close_plan, keeps_pane, mouse_before_grid, ClosePlan};
    use crate::mux::{Close, Mux};
    use winit::event::{ElementState, MouseButton};

    #[test]
    fn closing_the_last_demo_pane_keeps_one_tab_and_restarts_it_in_place() {
        let mut mux = Mux::new(7);
        let outcome = mux.close_pane(7).expect("the last pane");
        assert_eq!(outcome, Close::Window, "Mux leaves the last tab in place");
        assert_eq!(close_plan(outcome, 7, true), ClosePlan::Restart(7));
        assert_eq!(mux.tabs().len(), 1, "no extra ghost tab");
        assert_eq!(mux.panes(), vec![7], "the same pane restarts");
        assert_eq!(mux.focused(), 7);
    }

    #[test]
    fn closing_the_last_real_pane_still_asks_the_window_to_exit() {
        let mut mux = Mux::new(7);
        let outcome = mux.close_pane(7).expect("the last pane");
        assert_eq!(close_plan(outcome, 7, false), ClosePlan::ExitWindow);
    }

    #[test]
    fn closing_a_demo_tab_with_another_tab_still_removes_it() {
        let mut mux = Mux::new(0);
        mux.new_tab(1);
        let outcome = mux.close_pane(1).expect("the second tab");
        assert_eq!(outcome, Close::Tab(1));
        assert_eq!(close_plan(outcome, 1, true), ClosePlan::Removed);
        assert_eq!(mux.tabs().len(), 1);
        assert_eq!(mux.panes(), vec![0]);
    }

    #[test]
    fn a_left_release_ends_a_drag_even_when_the_grid_ignores_the_event() {
        let mut down = true;
        assert!(mouse_before_grid(
            &mut down,
            ElementState::Released,
            MouseButton::Left,
            true
        ));
        assert!(!down, "a release over the scrim or a panel ends the drag");
        let mut down = true;
        assert!(!mouse_before_grid(
            &mut down,
            ElementState::Released,
            MouseButton::Left,
            false
        ));
        assert!(!down);
    }

    #[test]
    fn a_press_or_other_button_leaves_the_drag_state_alone() {
        let mut down = true;
        assert!(mouse_before_grid(
            &mut down,
            ElementState::Pressed,
            MouseButton::Left,
            true
        ));
        assert!(down);
        assert!(mouse_before_grid(
            &mut down,
            ElementState::Released,
            MouseButton::Right,
            true
        ));
        assert!(down);
    }

    #[test]
    fn a_profile_pane_keeps_its_place_by_the_switch() {
        assert!(!keeps_pane(false, false, true), "a local shell closes");
        assert!(
            !keeps_pane(false, true, false),
            "a local shell is not a connection"
        );
        assert!(keeps_pane(true, true, true), "a lost connection stays");
        assert!(keeps_pane(true, true, false), "a lost connection stays");
        assert!(
            !keeps_pane(true, false, true),
            "a profile that exited closes with the switch on"
        );
        assert!(
            keeps_pane(true, false, false),
            "and waits for a key with the switch off"
        );
    }
}
