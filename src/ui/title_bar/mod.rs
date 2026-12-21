//! The title bar: the logo dots, the tabs with their close button, and the new-tab
//! button.
//!
//! The bar is the window's own title bar, not the desktop's, as `docs/ui-brief.md` asks.
//! It is drawn with egui (ADR 0008) so it can hover: a widget answers the pointer, and
//! the same answer decides the colour it paints.
//!
//! `chrome` draws the logo and the window buttons, `tabs` draws the strip with its drag
//! and new-tab button, and `menu` opens the bar's and the tab's menus.
//!
//! No colour and no word lives here: the colours come from the Material roles, the
//! words from `strings`.

use egui::{Color32, Rect, Stroke};

use crate::config::SidebarSide;
use crate::theme::Theme;
use crate::ui::controls::paint;
use crate::ui::corners;
use crate::ui::material::roles::Roles;

use super::tab_menu;

mod chrome;
mod menu;
mod strip;
mod tabs;

/// The bar's height in logical points.
pub const HEIGHT: f32 = 38.0;
/// The width of one window button at the right end of the bar.
pub const CONTROL: f32 = 34.0;
/// How long the tabs keep their width after one of them closed. They close ranks at once,
/// so the next tab is under the hand; only their width waits, so a hand closing several
/// finds the same cross where it left it.
pub(super) const HOLD: std::time::Duration = std::time::Duration::from_millis(600);

/// What a click on the bar means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Show this tab.
    FocusTab(usize),
    /// Close this tab and its panes.
    CloseTab(usize),
    /// Move a tab to its new place after a drag.
    ReorderTab { from: usize, to: usize },
    /// Pin or unpin a tab from its menu.
    PinTab { index: usize, pinned: bool },
    /// Copy a tab and its split layout from its menu.
    DuplicateTab(usize),
    /// Give a tab a custom name, or clear it back to the default name.
    RenameTab { index: usize, name: Option<String> },
    /// Add a tab.
    NewTab,
    /// Open the settings panel, from the button shown when the sidebar is hidden.
    Settings,
    /// A press on the bar itself: the window follows the pointer, because it has no frame
    /// of its own to drag.
    MoveWindow,
    /// The window goes to the task bar.
    Minimize,
    /// The window fills the screen, or gives the screen back.
    Maximize,
    /// The window closes.
    CloseWindow,
    /// A right press on the bar, at this point of it: the desktop's own window menu, with
    /// the desktop's own actions. It is asked for rather than copied, so a resize or a
    /// move arrives with every other action the desktop knows.
    ShowMenu { x: i32, y: i32 },
}

/// One tab as the bar shows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Tab {
    /// The tab's title; an empty one shows `strings::FALLBACK_TITLE`.
    pub title: String,
    pub active: bool,
    /// True while the tab is pinned to the front.
    pub pinned: bool,
    /// True when `title` is a custom name rather than the profile or host default.
    pub custom: bool,
}

/// One tab as the last frame drew it.
#[derive(Debug, Clone)]
pub struct Drawn {
    pub rect: Rect,
    pub label: String,
    pub fill: Color32,
    pub text: Color32,
    pub hovered: bool,
    pub active: bool,
    pub pinned: bool,
    /// Where the pin icon was drawn before the title, when the tab is pinned.
    pub pin: Option<Rect>,
    /// False when the label had no room for the close button, or the tab is pinned.
    pub closable: bool,
}

/// What the last frame drew and where, so a test can aim a click at it. The frame
/// keeps it, and the click of the next frame lands on it.
pub struct Bar {
    pub hits: Vec<(Rect, Action)>,
    pub tabs: Vec<Drawn>,
    /// Where the logo was drawn, so a test can check the tabs clear it.
    pub logo: Rect,
    /// The band the tabs live in, and the width each one was drawn at.
    pub strip: Rect,
    /// Where the settings button was drawn, while the sidebar is hidden.
    pub settings: Rect,
    pub tab_width: f32,
    /// Whether each tab starts with its number, as in `2:shell`.
    pub tab_numbers: bool,
    /// How far the strip can scroll, and how far it has: both 0 while the tabs fit.
    pub scroll_max: f32,
    pub scroll: f32,
    /// What the wheel said over the strip this frame, after the pointer's share.
    pub wheel: f32,
    /// The tab that was active on the frame before, so a change can bring it into view.
    pub active: Option<usize>,
    /// Where the menu is, while it is open, and the room it took when it was drawn.
    pub menu: Option<egui::Pos2>,
    pub menu_rect: Option<Rect>,
    /// The desktop shows a window menu of its own, so a right press is handed to it. A
    /// desktop without one gets the menu drawn here.
    pub system_menu: bool,
    /// The width the tabs had when one of them closed, and when: the width holds until
    /// `HOLD` is up, the places do not.
    pub width_hold: Option<(f32, std::time::Instant)>,
    /// The tab being dragged, while a drag is under way, and where it would land.
    pub drag: Option<usize>,
    pub drop_at: Option<usize>,
    /// How far from the dragged tab's left edge the pointer took hold, in points.
    pub drag_grab: f32,
    /// The tab's menu and rename popup, both opened from the bar.
    pub tab_menu: tab_menu::State,
}

impl Default for Bar {
    fn default() -> Self {
        Self {
            hits: Vec::new(),
            tabs: Vec::new(),
            logo: Rect::NOTHING,
            strip: Rect::NOTHING,
            settings: Rect::NOTHING,
            tab_width: 0.0,
            tab_numbers: true,
            scroll_max: 0.0,
            scroll: 0.0,
            wheel: 0.0,
            active: None,
            menu: None,
            menu_rect: None,
            system_menu: false,
            width_hold: None,
            drag: None,
            drop_at: None,
            drag_grab: 0.0,
            tab_menu: tab_menu::State::default(),
        }
    }
}

impl Bar {
    /// Remembers that a tab closed: the rest keep the width they have for a moment, so a
    /// hand that is closing several is not moved off the cross it aimed at.
    pub fn note_closed(&mut self) {
        self.width_hold = Some((self.tab_width, std::time::Instant::now()));
    }

    /// Closes the bar's own menu. Escape does this from the window, which is the only
    /// place the key reaches now that the keyboard is the terminal's.
    pub fn close_menu(&mut self) {
        self.menu = None;
        self.menu_rect = None;
        self.tab_menu.close();
        self.drag = None;
        self.drop_at = None;
        self.drag_grab = 0.0;
    }

    /// True while the bar's own menu or a tab's menu or rename field is open.
    pub fn menu_open(&self) -> bool {
        self.menu.is_some() || self.tab_menu.is_open()
    }

    /// True while a tab name is being typed, so the shell keeps the keyboard.
    pub fn renaming(&self) -> bool {
        self.tab_menu.renaming()
    }

    /// The action a click at `pos` means, in the layout of the last frame.
    pub fn hit(&self, pos: egui::Pos2) -> Option<Action> {
        self.hits
            .iter()
            .find(|(rect, _)| rect.contains(pos))
            .map(|(_, action)| action.clone())
    }
}

/// Draws the bar for one frame and answers what a click did, if one landed.
pub fn show(
    ctx: &egui::Context,
    theme: &Theme,
    tabs: &[Tab],
    bar: &mut Bar,
    logo: bool,
    show_settings: bool,
    side: SidebarSide,
) -> Option<Action> {
    bar.hits.clear();
    bar.tabs.clear();
    bar.settings = Rect::NOTHING;
    let ui_theme = &theme.ui;
    let roles = Roles::of(theme);
    let mut action = None;
    let pointer = ctx.input(|input| input.pointer.interact_pos());
    // The press is read from the events, not from the pointer's state: a press and its
    // release can arrive in the same frame, and then the pointer is no longer down.
    let right_press = ctx.input(|input| {
        input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::PointerButton {
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    ..
                }
            )
        })
    });
    let right_at = right_press.then_some(pointer).flatten();

    let frame = egui::Frame::NONE.fill(paint::colour(roles.bar));
    egui::TopBottomPanel::top("title-bar")
        .exact_height(HEIGHT)
        .show_separator_line(false)
        .frame(frame)
        .show(ctx, |ui| {
            let full = ui.max_rect();

            // Where the rail sits under the bar, a short line across the rail's width
            // marks the border between the two bands. The rest of the bar's floor has no
            // line: the bar and the grid are told apart by their fill and the fillet.
            if !show_settings {
                let (from, to) = corners::title_seam(full, side);
                ui.painter().hline(
                    egui::Rangef::new(from, to),
                    full.bottom() - 0.5,
                    Stroke::new(1.0_f32, paint::colour(roles.outline)),
                );
            }

            let x = chrome::logo(ui, ui_theme, full, bar, logo);
            let controls = chrome::controls(full);
            action = tabs::show(
                ctx,
                ui,
                theme,
                tabs,
                bar,
                strip::Placement {
                    pointer,
                    right_at,
                    full,
                    controls,
                    left: x,
                    show_settings,
                },
            );
            if show_settings {
                if let Some(chosen) = chrome::settings_button(ui, theme, controls, bar) {
                    action = Some(chosen);
                }
            }
            if let Some(chosen) = chrome::window_buttons(ui, theme, controls, bar) {
                action = Some(chosen);
            }

            // A press anywhere on the bar that is not on a tab or a button moves the
            // window, the way a title bar's does: the press goes to the desktop at once,
            // so the window follows the hand with no threshold and no delay. It is asked
            // last, so every widget above has already said whether the press was its.
            if ui.input(|input| input.pointer.primary_pressed()) {
                if let Some(pos) = ui.input(|input| input.pointer.interact_pos()) {
                    if full.contains(pos) && bar.hit(pos).is_none() {
                        action = Some(Action::MoveWindow);
                    }
                }
            }
        });

    // A held width is let go on its own, so the frame that lets it go needs no input.
    if let Some((_, at)) = bar.width_hold {
        ctx.request_repaint_after(HOLD.saturating_sub(at.elapsed()));
    }

    menu::show(ctx, theme, tabs, bar, pointer, right_press, action)
}
