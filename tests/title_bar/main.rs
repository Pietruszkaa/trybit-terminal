//! The title bar, drawn with egui: the tabs, the close button, the new-tab button, and
//! what a click and a hover on each of them do. No window is needed: an egui context
//! takes raw input, so a click can be aimed at the rect the last frame drew.
//!
//! The tests live in the focused modules beside this file and share the helpers below.

mod bar;
mod drag;
mod menu;
mod pinned;
mod strip;
mod tabs;

use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::config::SidebarSide;
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::title_bar::{show, Action, Bar, Tab};

/// A context with the terminal's face in it, so a tab is as wide as its text.
pub(crate) fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

pub(crate) fn theme() -> Theme {
    Theme::default()
}

pub(crate) fn tabs() -> Vec<Tab> {
    vec![
        Tab {
            title: "sh".to_string(),
            active: false,
            pinned: false,
            custom: false,
        },
        Tab {
            title: "sh".to_string(),
            active: true,
            pinned: false,
            custom: false,
        },
    ]
}

pub(crate) struct Frame {
    pub(crate) action: Option<Action>,
    pub(crate) bar: Bar,
}

/// Runs one frame of the bar at `width` points with the events given.
pub(crate) fn frame_with(ctx: &Context, tabs: &[Tab], events: Vec<Event>, width: f32) -> Frame {
    let mut bar = Bar::default();
    let action = run(ctx, tabs, events, width, &mut bar);
    Frame { action, bar }
}

/// One more frame on the bar of the frame before, as the window does: the strip keeps
/// where it was pushed across frames.
pub(crate) fn run(
    ctx: &Context,
    tabs: &[Tab],
    events: Vec<Event>,
    width: f32,
    bar: &mut Bar,
) -> Option<Action> {
    let mut action = None;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, 600.0))),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        action = show(ctx, &theme(), tabs, bar, true, false, SidebarSide::Right);
    });
    action
}

pub(crate) fn press(at: Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    vec![Event::PointerMoved(at), button(true), button(false)]
}

/// The centre of the first hit that means `wanted`.
pub(crate) fn centre(bar: &Bar, wanted: Action) -> Pos2 {
    bar.hits
        .iter()
        .find(|(_, action)| *action == wanted)
        .map(|(rect, _)| rect.center())
        .unwrap_or_else(|| panic!("no rect for {wanted:?}"))
}

pub(crate) fn many(count: usize, active: usize) -> Vec<Tab> {
    (0..count)
        .map(|index| Tab {
            title: "sh".to_string(),
            active: index == active,
            pinned: false,
            custom: false,
        })
        .collect()
}

pub(crate) fn pinned_tabs() -> Vec<Tab> {
    vec![
        Tab {
            title: "work".to_string(),
            active: false,
            pinned: true,
            custom: true,
        },
        Tab {
            title: "sh".to_string(),
            active: true,
            pinned: false,
            custom: false,
        },
    ]
}

pub(crate) fn right_press(at: Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    vec![Event::PointerMoved(at), button(true), button(false)]
}
