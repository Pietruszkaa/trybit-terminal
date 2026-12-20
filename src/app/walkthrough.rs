//! Walkthrough mode in the app: snapshot the real state, swap in the built-in demo
//! config and its panes, hold every write and the file watcher, then put the real state
//! back when the card closes.

use super::*;
use crate::ui::walkthrough::demo::Demo;

/// The real window and its sessions while the walkthrough runs in front of them.
pub(super) struct Snapshot {
    pub config: Config,
    pub view_theme: Theme,
    pub view_theme_target: String,
    pub view_font: Fonts,
    pub view_font_size: f32,
    pub mux: Option<Mux>,
    pub sessions: HashMap<PaneId, Session>,
    pub tab_profiles: HashMap<PaneId, String>,
    pub dead: HashSet<PaneId>,
    pub sidebar: Sidebar,
    pub session_cleared: bool,
    pub keep_broken_session: bool,
}

/// One open walkthrough: the real state, the demo folder and whether this was the
/// first-run one.
pub(super) struct Active {
    pub snapshot: Snapshot,
    demo: Demo,
    pub first_run: bool,
}

impl App {
    /// Enters walkthrough mode on a fresh demo config. `first_run` is true when
    /// `ui.onboarding` opened it; only then does closing clear that key.
    pub(super) fn start_walkthrough(&mut self, first_run: bool) {
        if self.walkthrough.is_some() {
            return;
        }
        let demo = match Demo::build(&self.config) {
            Ok(demo) => demo,
            Err(message) => {
                eprintln!("{message}");
                return;
            }
        };
        let snapshot = Snapshot {
            config: self.config.clone(),
            view_theme: self.view_theme.clone(),
            view_theme_target: self.view_theme_target.clone(),
            view_font: self.view_font.clone(),
            view_font_size: self.view_font_size,
            mux: self.mux.take(),
            sessions: std::mem::take(&mut self.sessions),
            tab_profiles: std::mem::take(&mut self.tab_profiles),
            dead: std::mem::take(&mut self.dead),
            sidebar: self.sidebar.clone(),
            session_cleared: self.session_cleared,
            keep_broken_session: self.keep_broken_session,
        };
        self.selection = None;
        self.pointer_down = false;
        self.wheel = 0.0;

        // The demo config takes the user's look, then its own profiles, snippets and
        // keys. The rail is shown and the status bar is on so their steps have controls.
        self.config = demo.config.clone();
        self.sidebar = Sidebar::with_visible(true);
        self.sidebar.set_side(self.config.sidebar_side);
        self.mux = Some(Mux::new(0));
        self.tab_profiles.clear();
        self.sessions.clear();
        self.dead.clear();
        if let Some(window) = self.window.as_ref() {
            self.grid = self.grid_for(window.inner_size());
        }
        if let Some(profile) = self.config.profiles.first().cloned() {
            if let Some((program, args)) = profile.start(&self.config.profiles) {
                self.tab_profiles.insert(0, profile.name.clone());
                self.refresh_look(true);
                let rect = self.pane_area();
                if let Err(message) = self.start_session_with(0, rect, &program, &args, &[]) {
                    eprintln!("walkthrough: {message}");
                }
            }
        }
        self.walkthrough = Some(Active {
            snapshot,
            demo,
            first_run,
        });
        if let Some(shell) = &mut self.ui {
            shell.open_walkthrough();
        }
        self.refresh_look(true);
        self.fit_grid();
        self.relayout();
        self.redraw();
    }

    /// Leaves walkthrough mode: closes the demo panes, restores the real state exactly,
    /// then applies a held config reload and clears `ui.onboarding` for a first run.
    pub(super) fn close_walkthrough(&mut self) {
        let Some(active) = self.walkthrough.take() else {
            return;
        };
        for session in self.sessions.values_mut() {
            session.close();
        }
        self.sessions.clear();
        if let Some(shell) = &mut self.ui {
            shell.close_walkthrough();
        }
        let Active {
            snapshot,
            demo,
            first_run,
        } = active;
        let Snapshot {
            config,
            view_theme,
            view_theme_target,
            view_font,
            view_font_size,
            mux,
            sessions,
            tab_profiles,
            dead,
            sidebar,
            session_cleared,
            keep_broken_session,
        } = snapshot;
        self.config = config;
        self.view_theme = view_theme;
        self.view_theme_target = view_theme_target;
        self.view_font = view_font;
        self.view_font_size = view_font_size;
        self.mux = mux;
        self.sessions = sessions;
        self.tab_profiles = tab_profiles;
        self.dead = dead;
        self.sidebar = sidebar;
        self.session_cleared = session_cleared;
        self.keep_broken_session = keep_broken_session;
        self.sampler.set_mounts(self.config.disk_mounts.clone());
        // A font or size change in the demo Settings changed the cell; put the real font
        // back in the renderer before the grid is sized again.
        self.apply_font();
        self.selection = None;
        self.pointer_down = false;
        self.wheel = 0.0;
        let pending_reload = self.walkthrough_pending_reload;
        self.walkthrough_pending_reload = false;
        // The demo folder and its script go away with the demo value.
        drop(demo);
        if pending_reload {
            self.reload();
        }
        if first_run {
            self.config.onboarding = false;
            self.save_config();
        }
        self.refresh_look(true);
        self.fit_grid();
        self.relayout();
        self.redraw();
    }

    /// Keeps the real panes draining while the demo panes have the window.
    pub(super) fn poll_real_sessions(&mut self) {
        if let Some(active) = &mut self.walkthrough {
            for session in active.snapshot.sessions.values_mut() {
                let _ = session.poll();
            }
        }
    }

    /// Writes the snapshot's real tabs to the session file during a walkthrough, so a
    /// close never saves the demo tabs.
    pub(super) fn save_snapshot_session(&self, active: &Active) {
        let snapshot = &active.snapshot;
        save_session_file(
            &self.session_path(),
            snapshot.config.restore_session,
            snapshot.session_cleared,
            snapshot.keep_broken_session,
            snapshot.mux.as_ref(),
            &snapshot.sessions,
            &snapshot.tab_profiles,
        );
    }
}

/// Writes one window's tabs to `path`, or removes the file when the last tab was closed
/// on purpose. Shared by the live window and the walkthrough snapshot.
pub(super) fn save_session_file(
    path: &Option<PathBuf>,
    restore: bool,
    cleared: bool,
    keep_broken: bool,
    mux: Option<&Mux>,
    sessions: &HashMap<PaneId, Session>,
    tab_profiles: &HashMap<PaneId, String>,
) {
    if !restore || keep_broken {
        return;
    }
    let Some(path) = path else {
        return;
    };
    if cleared {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => eprintln!("session: cannot remove {}: {err}", path.display()),
        }
        return;
    }
    let Some(mux) = mux else {
        return;
    };
    let mut states = HashMap::new();
    for tab in mux.tabs() {
        for pane in tab.panes() {
            let profile = tab_profiles.get(&pane).cloned();
            let session = sessions.get(&pane);
            let cwd = if profile.is_none() {
                session
                    .and_then(Session::cwd)
                    .and_then(|path| path.to_str().map(str::to_string))
            } else {
                None
            };
            let scrollback = session.map(Session::history_lines).unwrap_or_default();
            states.insert(
                pane,
                PaneState {
                    profile,
                    cwd,
                    scrollback,
                },
            );
        }
    }
    let state = WindowState::capture(mux, &states);
    if let Err(message) = state.save(path) {
        eprintln!("session: {message}");
    }
}
