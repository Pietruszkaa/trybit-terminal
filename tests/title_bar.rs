//! The title bar, drawn with egui: the tabs, the close button, the new-tab button, and
//! what a click and a hover on each of them do. No window is needed: an egui context
//! takes raw input, so a click can be aimed at the rect the last frame drew.

use egui::{pos2, vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::layout::{bar_height, grid_for};
use trybit_terminal::ui::title_bar::{show, Action, Bar, Tab, HEIGHT};

/// A context with the terminal's face in it, so a tab is as wide as its text.
fn context() -> Context {
    trybit_terminal::ui::shell::context("")
}

fn theme() -> Theme {
    Theme::default()
}

fn tabs() -> Vec<Tab> {
    vec![
        Tab {
            title: "sh".to_string(),
            active: false,
        },
        Tab {
            title: "sh".to_string(),
            active: true,
        },
    ]
}

struct Frame {
    action: Option<Action>,
    bar: Bar,
}

/// Runs one frame of the bar at `width` points with the events given.
fn frame_with(ctx: &Context, tabs: &[Tab], events: Vec<Event>, width: f32) -> Frame {
    let mut bar = Bar::default();
    let mut action = None;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(width, HEIGHT))),
        events,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        action = show(ctx, &theme(), tabs, &mut bar);
    });
    Frame { action, bar }
}

fn press(at: Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    vec![Event::PointerMoved(at), button(true), button(false)]
}

/// The centre of the first hit that means `wanted`.
fn centre(bar: &Bar, wanted: Action) -> Pos2 {
    bar.hits
        .iter()
        .find(|(_, action)| *action == wanted)
        .map(|(rect, _)| rect.center())
        .unwrap_or_else(|| panic!("no rect for {wanted:?}"))
}

#[test]
fn the_bar_carries_a_numbered_tab_per_tab_and_the_new_tab_button() {
    let ctx = context();
    let drawn = frame_with(&ctx, &tabs(), vec![], 800.0);
    let labels: Vec<&str> = drawn
        .bar
        .tabs
        .iter()
        .map(|tab| tab.label.as_str())
        .collect();
    assert_eq!(labels, ["1:sh", "2:sh"]);
    let width = drawn.bar.tabs[0].rect.width();
    assert!(
        width > 40.0,
        "the label is measured with a real font: {width} points"
    );
    assert_eq!(drawn.bar.hits.len(), 4, "two tabs, one cross, one button");
    assert!(
        drawn.bar.tabs[0].rect.left() > drawn.bar.logo.right(),
        "the tabs start after the logo, chevron and dots"
    );
    assert!(
        drawn.bar.logo.height() <= HEIGHT,
        "the logo fits the bar: {:?}",
        drawn.bar.logo
    );
    assert!(drawn
        .bar
        .hits
        .iter()
        .any(|(_, a)| *a == Action::FocusTab(1)));
    assert!(drawn.bar.hits.iter().any(|(_, a)| *a == Action::NewTab));
}

#[test]
fn the_active_tab_carries_the_accent_and_the_others_stay_plain() {
    let ctx = context();
    let drawn = frame_with(&ctx, &tabs(), vec![], 800.0);
    let theme = theme();
    let first = &drawn.bar.tabs[0];
    let second = &drawn.bar.tabs[1];
    assert_eq!(
        second.fill,
        egui::Color32::from_rgb(theme.ui.accent.r, theme.ui.accent.g, theme.ui.accent.b),
        "the active tab takes the accent token"
    );
    assert_eq!(
        second.text,
        egui::Color32::from_rgb(
            theme.ui.accent_contrast.r,
            theme.ui.accent_contrast.g,
            theme.ui.accent_contrast.b
        )
    );
    assert_eq!(first.fill, egui::Color32::TRANSPARENT);
    assert_eq!(
        first.text,
        egui::Color32::from_rgb(
            theme.ui.text_muted.r,
            theme.ui.text_muted.g,
            theme.ui.text_muted.b
        )
    );
}

#[test]
fn hovering_a_tab_lights_it() {
    let ctx = context();
    let plain = frame_with(&ctx, &tabs(), vec![], 800.0);
    let at = plain.bar.tabs[0].rect.center();
    let hovered = frame_with(&ctx, &tabs(), vec![Event::PointerMoved(at)], 800.0);
    let theme = theme();
    assert!(!plain.bar.tabs[0].hovered);
    assert!(hovered.bar.tabs[0].hovered, "the pointer is over the tab");
    assert_eq!(
        hovered.bar.tabs[0].fill,
        egui::Color32::from_rgb(
            theme.ui.surface_2.r,
            theme.ui.surface_2.g,
            theme.ui.surface_2.b
        ),
        "a hovered tab takes the raised surface token"
    );
}

#[test]
fn a_click_on_a_tab_picks_it() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    let at = first.bar.tabs[0].rect.center();
    assert_eq!(first.bar.hit(at), Some(Action::FocusTab(0)));
    let clicked = frame_with(&ctx, &tabs(), press(at), 800.0);
    assert_eq!(clicked.action, Some(Action::FocusTab(0)));
}

#[test]
fn a_click_on_the_cross_closes_that_tab() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    let at = centre(&first.bar, Action::CloseTab(1));
    let clicked = frame_with(&ctx, &tabs(), press(at), 800.0);
    assert_eq!(
        clicked.action,
        Some(Action::CloseTab(1)),
        "the cross answers before the tab under it"
    );
}

#[test]
fn a_click_on_the_button_at_the_right_end_asks_for_a_new_tab() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    let at = centre(&first.bar, Action::NewTab);
    assert!(at.x > 700.0, "the button sits at the right end: {at:?}");
    let clicked = frame_with(&ctx, &tabs(), press(at), 800.0);
    assert_eq!(clicked.action, Some(Action::NewTab));
}

#[test]
fn a_click_on_the_empty_part_of_the_bar_does_nothing() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    // Right of the last tab and left of the button.
    let last = first.bar.tabs[1].rect.right();
    let plus = first
        .bar
        .hits
        .iter()
        .find(|(_, a)| *a == Action::NewTab)
        .map(|(r, _)| r.left())
        .expect("button");
    assert!(plus > last, "there is an empty gap to click");
    let at = pos2((last + plus) / 2.0, HEIGHT / 2.0);
    assert_eq!(first.bar.hit(at), None);
    assert_eq!(frame_with(&ctx, &tabs(), press(at), 800.0).action, None);
    // The logo is not a button either.
    assert_eq!(
        frame_with(&ctx, &tabs(), press(pos2(4.0, HEIGHT / 2.0)), 800.0).action,
        None
    );
}

#[test]
fn a_narrow_bar_keeps_the_new_tab_button_and_cuts_the_tabs() {
    let ctx = context();
    let drawn = frame_with(&ctx, &tabs(), vec![], 160.0);
    let at = centre(&drawn.bar, Action::NewTab);
    assert!(at.x < 160.0 && at.x > 130.0, "the button stays at the end");
    let button = drawn
        .bar
        .hits
        .iter()
        .find(|(_, action)| *action == Action::NewTab)
        .map(|(rect, _)| *rect)
        .expect("the button");
    for tab in &drawn.bar.tabs {
        assert!(
            tab.rect.right() <= button.left(),
            "a tab never runs under the button: {:?}",
            tab.rect
        );
    }
}

#[test]
fn a_tab_without_a_title_shows_the_fallback_word() {
    let ctx = context();
    let tabs = vec![Tab {
        title: String::new(),
        active: true,
    }];
    let drawn = frame_with(&ctx, &tabs, vec![], 800.0);
    assert_eq!(drawn.bar.tabs[0].label, "1:shell");
}

#[test]
fn the_bar_off_switch_gives_the_whole_window_to_the_terminal() {
    assert_eq!(bar_height(1.0, true), 34);
    assert_eq!(bar_height(1.0, false), 0, "the switch takes the band away");
    assert_eq!(
        bar_height(2.0, true),
        68,
        "the bar follows the display scale"
    );
    // A 2560x1440 window with a 9x20 cell: 70 rows below the bar, 72 without it.
    assert_eq!(grid_for((2560, 1440), (9, 20), 34).1, 70);
    assert_eq!(grid_for((2560, 1440), (9, 20), 0).1, 72);
    assert_eq!(grid_for((2560, 1440), (9, 20), 34).0, 284);
    // A window shorter than the bar still asks for one row, never zero.
    assert_eq!(grid_for((2560, 20), (9, 20), 34).1, 1);
}
