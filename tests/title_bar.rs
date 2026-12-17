//! The title bar, drawn with egui: the tabs, the close button, the new-tab button, and
//! what a click and a hover on each of them do. No window is needed: an egui context
//! takes raw input, so a click can be aimed at the rect the last frame drew.

use egui::{
    pos2, vec2, Context, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect,
};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::layout::{bar_height, grid_for, sidebar_width, status_height};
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

struct Frame {
    action: Option<Action>,
    bar: Bar,
}

/// Runs one frame of the bar at `width` points with the events given.
fn frame_with(ctx: &Context, tabs: &[Tab], events: Vec<Event>, width: f32) -> Frame {
    let mut bar = Bar::default();
    let action = run(ctx, tabs, events, width, &mut bar);
    Frame { action, bar }
}

/// One more frame on the bar of the frame before, as the window does: the strip keeps
/// where it was pushed across frames.
fn run(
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
        action = show(ctx, &theme(), tabs, bar, true);
    });
    action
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
    assert_eq!(
        drawn.bar.hits.len(),
        7,
        "two tabs, one cross, the new-tab button and three window buttons"
    );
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
fn the_new_tab_button_follows_the_last_tab() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    let at = centre(&first.bar, Action::NewTab);
    let last = first.bar.tabs[1].rect.right();
    assert!(
        at.x > last && at.x < last + 4.0 + 34.0,
        "the button sits beside the last tab: {at:?}, tab ends at {last}"
    );
    let clicked = frame_with(&ctx, &tabs(), press(at), 800.0);
    assert_eq!(clicked.action, Some(Action::NewTab));
}

#[test]
fn the_bar_carries_the_three_window_buttons_at_its_right_end() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    for (index, wanted) in [Action::Minimize, Action::Maximize, Action::CloseWindow]
        .into_iter()
        .enumerate()
    {
        let at = centre(&first.bar, wanted.clone());
        assert!(
            at.x > 800.0 - 3.0 * 34.0 && at.x < 800.0,
            "button {index} is at the right end: {at:?}"
        );
        let clicked = frame_with(&ctx, &tabs(), press(at), 800.0);
        assert_eq!(clicked.action, Some(wanted));
    }
}

#[test]
fn a_press_on_the_bar_moves_the_window() {
    let ctx = context();
    let press_at = pos2(560.0, HEIGHT / 2.0);
    let events = vec![
        Event::PointerMoved(press_at),
        Event::PointerButton {
            pos: press_at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::default(),
        },
    ];
    assert_eq!(
        frame_with(&ctx, &tabs(), events, 800.0).action,
        Some(Action::MoveWindow),
        "the press on the bar hands the move to the desktop"
    );
    // A press on a tab is the tab's, not the bar's.
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    let on_tab = first.bar.tabs[0].rect.center();
    let events = vec![
        Event::PointerMoved(on_tab),
        Event::PointerButton {
            pos: on_tab,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::default(),
        },
    ];
    assert_ne!(
        frame_with(&ctx, &tabs(), events, 800.0).action,
        Some(Action::MoveWindow),
        "a press on a tab is the tab's, never the bar's"
    );
}

#[test]
fn the_cross_shows_on_the_tab_under_the_pointer() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    assert!(first.bar.tabs[1].closable, "the active tab carries a cross");
    assert!(
        !first.bar.tabs[0].closable,
        "an inactive tab keeps its width for its name"
    );
    let at = first.bar.tabs[0].rect.center();
    let hovered = frame_with(&ctx, &tabs(), vec![Event::PointerMoved(at)], 800.0);
    assert!(
        hovered.bar.tabs[0].closable,
        "the tab under the pointer carries a cross"
    );
}

#[test]
fn a_click_on_the_empty_part_of_the_bar_is_a_move_not_a_button() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    // Right of the new-tab button, where the strip has no tab.
    let plus = first
        .bar
        .hits
        .iter()
        .find(|(_, a)| *a == Action::NewTab)
        .map(|(r, _)| *r)
        .expect("button");
    let at = pos2(plus.right() + 40.0, HEIGHT / 2.0);
    assert_eq!(first.bar.hit(at), None, "the empty bar is no button");
    assert_eq!(
        frame_with(&ctx, &tabs(), press(at), 800.0).action,
        Some(Action::MoveWindow),
        "the empty bar is the handle the window is dragged by"
    );
    // The logo is part of the handle too: a press there moves the window.
    assert_eq!(
        frame_with(&ctx, &tabs(), press(pos2(4.0, HEIGHT / 2.0)), 800.0).action,
        Some(Action::MoveWindow)
    );
}

#[test]
fn the_logo_can_be_hidden_and_the_tabs_move_left() {
    let ctx = context();
    let mut bar = Bar::default();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        show(ctx, &theme(), &tabs(), &mut bar, false);
    });
    assert_eq!(bar.logo, Rect::NOTHING, "no logo is drawn");
    assert!(
        bar.tabs[0].rect.left() < 20.0,
        "the first tab takes the logo's place: {:?}",
        bar.tabs[0].rect
    );
}

#[test]
fn a_narrow_bar_keeps_the_new_tab_button_and_cuts_the_tabs() {
    let ctx = context();
    let drawn = frame_with(&ctx, &tabs(), vec![], 300.0);
    let at = centre(&drawn.bar, Action::NewTab);
    assert!(
        at.x < drawn.bar.strip.right() && at.x > drawn.bar.strip.left(),
        "the button stays inside the strip: {at:?}"
    );
    let button = drawn
        .bar
        .hits
        .iter()
        .find(|(_, action)| *action == Action::NewTab)
        .map(|(rect, _)| *rect)
        .expect("the button");
    for tab in &drawn.bar.tabs {
        assert!(
            !tab.rect.contains(button.center()),
            "a tab never covers the button: {:?}",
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
        pinned: false,
        custom: false,
    }];
    let drawn = frame_with(&ctx, &tabs, vec![], 800.0);
    assert_eq!(drawn.bar.tabs[0].label, "1:shell");
}

#[test]
fn the_bar_off_switch_gives_the_whole_window_to_the_terminal() {
    assert_eq!(bar_height(1.0, true), HEIGHT as u32);
    assert_eq!(bar_height(1.0, false), 0, "the switch takes the band away");
    assert_eq!(
        bar_height(2.0, true),
        HEIGHT as u32 * 2,
        "the bar follows the display scale"
    );
    // A 2560x1440 window with a 9x20 cell: 70 rows below a 38 point bar, 72 without it.
    assert_eq!(grid_for((2560, 1440), (9, 20), 38, 0, 0, 0).1, 70);
    assert_eq!(grid_for((2560, 1440), (9, 20), 0, 0, 0, 0).1, 72);
    assert_eq!(grid_for((2560, 1440), (9, 20), 38, 0, 0, 0).0, 284);
    // A window shorter than the bar still asks for one row, never zero.
    assert_eq!(grid_for((2560, 20), (9, 20), 38, 0, 0, 0).1, 1);
    // A margin takes the same border off every side: 8 px each way, so two rows less.
    assert_eq!(grid_for((2560, 1440), (9, 20), 38, 0, 0, 8).1, 69);
    assert_eq!(grid_for((2560, 1440), (9, 20), 38, 0, 0, 8).0, 282);
    // The status bar takes its own band: 22 points, 44 at scale 2, nothing when off.
    assert_eq!(status_height(1.0, true), 22);
    assert_eq!(status_height(1.0, false), 0);
    assert_eq!(status_height(2.0, true), 44);
    assert_eq!(grid_for((2560, 1440), (9, 20), 38, 22, 0, 0).1, 69);
    // The sidebar takes the width it holds: the rail folded, the whole panel unfolded.
    assert_eq!(sidebar_width(1.0, 56.0), 56);
    assert_eq!(sidebar_width(1.0, 220.0), 220);
    assert_eq!(sidebar_width(2.0, 220.0), 440);
    assert_eq!(grid_for((2560, 1440), (9, 20), 38, 22, 220, 0).0, 260);
}

fn many(count: usize, active: usize) -> Vec<Tab> {
    (0..count)
        .map(|index| Tab {
            title: "sh".to_string(),
            active: index == active,
            pinned: false,
            custom: false,
        })
        .collect()
}

#[test]
fn a_few_tabs_are_wide_and_all_the_same() {
    let ctx = context();
    let drawn = frame_with(&ctx, &many(3, 0), vec![], 800.0);
    assert_eq!(drawn.bar.tabs.len(), 3);
    assert_eq!(
        drawn.bar.tab_width, 180.0,
        "three tabs have the room to be wide"
    );
    assert_eq!(drawn.bar.scroll_max, 0.0, "nothing to scroll");
}

#[test]
fn tabs_narrow_as_they_multiply_and_stop_at_the_minimum() {
    let ctx = context();
    let six = frame_with(&ctx, &many(6, 0), vec![], 800.0);
    assert!(
        six.bar.tab_width < 180.0 && six.bar.tab_width > 90.0,
        "six tabs share the strip: {}",
        six.bar.tab_width
    );
    assert_eq!(six.bar.scroll_max, 0.0, "six still fit at that width");
    let many = frame_with(&ctx, &many(30, 0), vec![], 800.0);
    assert_eq!(many.bar.tab_width, 90.0, "no tab is narrower than 90");
    assert!(many.bar.scroll_max > 0.0, "thirty are past the room");
}

#[test]
fn the_strip_scrolls_under_the_wheel_when_the_tabs_do_not_fit() {
    let ctx = context();
    let first = frame_with(&ctx, &many(30, 0), vec![], 800.0);
    assert_eq!(first.bar.scroll, 0.0, "the first tab is in view first");
    let at = first.bar.strip.center();
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, -120.0),
        modifiers: Modifiers::default(),
    };
    let mut bar = first.bar;
    let _ = run(
        &ctx,
        &many(30, 0),
        vec![Event::PointerMoved(at), wheel],
        800.0,
        &mut bar,
    );
    let scrolled = Frame { action: None, bar };
    assert!(
        scrolled.bar.scroll > 0.0,
        "a wheel over the strip moves it: scroll {} wheel {} over {:?}",
        scrolled.bar.scroll,
        scrolled.bar.wheel,
        scrolled.bar.strip
    );
    assert!(scrolled.bar.scroll <= scrolled.bar.scroll_max);
}

#[test]
fn the_active_tab_is_kept_in_view() {
    let ctx = context();
    let drawn = frame_with(&ctx, &many(30, 29), vec![], 800.0);
    assert!(drawn.bar.scroll > 0.0, "the strip moved to the last tab");
    let active = drawn
        .bar
        .tabs
        .iter()
        .find(|tab| tab.active)
        .expect("the active tab is drawn");
    assert!(
        active.rect.left() >= drawn.bar.strip.left() - 1.0
            && active.rect.right() <= drawn.bar.strip.right() + 1.0,
        "the active tab is inside the strip: {:?} in {:?}",
        active.rect,
        drawn.bar.strip
    );
}

#[test]
fn a_tab_stands_on_the_floor_of_the_bar() {
    let ctx = context();
    let frame = frame_with(&ctx, &tabs(), Vec::new(), 800.0);
    assert_eq!(frame.bar.tabs.len(), 2);
    for tab in &frame.bar.tabs {
        assert_eq!(tab.rect.bottom(), HEIGHT, "the tab reaches the bar's floor");
        assert!(tab.rect.top() > 0.0, "and not past its top");
    }
    assert_eq!(frame.bar.strip.bottom(), HEIGHT);
}

#[test]
fn a_right_press_on_the_bar_opens_the_menu_and_a_press_outside_closes_it() {
    let ctx = context();
    let mut bar = Bar::default();
    // Right of the tabs, where the bar is nothing but bar.
    let at = pos2(560.0, HEIGHT / 2.0);
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(at), click(true), click(false)];
    run(&ctx, &tabs(), events, 800.0, &mut bar);
    assert!(bar.menu.is_some(), "the bar opens its menu");
    run(&ctx, &tabs(), vec![], 800.0, &mut bar);
    let rect = bar.menu_rect.expect("the menu is drawn on the next frame");
    let widest = ["New tab", "Minimize", "Maximize", "Close"]
        .iter()
        .map(|word| {
            ctx.fonts(|fonts| {
                fonts
                    .layout_no_wrap(
                        (*word).to_string(),
                        egui::FontId::proportional(13.0),
                        egui::Color32::WHITE,
                    )
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max);
    assert!(
        rect.width() > widest,
        "the menu has room for its words: {} for {widest}",
        rect.width()
    );
    assert!(
        rect.width() < widest + 40.0,
        "the menu is no wider than its words: {} for {widest}",
        rect.width()
    );
    assert!(rect.bottom() > HEIGHT, "it hangs below the bar");
    // A primary press right of the menu, and clear of the window buttons, closes it.
    let away = pos2(680.0, HEIGHT / 2.0);
    let press = |pressed| Event::PointerButton {
        pos: away,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(away), press(true), press(false)];
    run(&ctx, &tabs(), events, 800.0, &mut bar);
    assert!(bar.menu.is_none(), "a press outside the menu closes it");
}

#[test]
fn a_right_press_on_a_tab_does_not_open_the_bar_menu() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    let at = first.bar.tabs[0].rect.center();
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(at), click(true), click(false)];
    let frame = frame_with(&ctx, &tabs(), events, 800.0);
    assert!(frame.bar.menu.is_none(), "a tab is not the bar");
}

#[test]
fn a_desktop_with_a_window_menu_is_asked_for_it() {
    let ctx = context();
    let mut bar = Bar {
        system_menu: true,
        ..Bar::default()
    };
    let at = pos2(560.0, HEIGHT / 2.0);
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let events = vec![Event::PointerMoved(at), click(true), click(false)];
    let action = run(&ctx, &tabs(), events, 800.0, &mut bar);
    assert_eq!(
        action,
        Some(Action::ShowMenu {
            x: 560,
            y: (HEIGHT / 2.0) as i32
        }),
        "the press goes to the desktop's own menu"
    );
    assert!(bar.menu.is_none(), "and no menu of ours is drawn");
}

#[test]
fn a_tab_that_is_only_hovered_closes_on_one_press() {
    let ctx = context();
    let first = frame_with(&ctx, &tabs(), vec![], 800.0);
    // The second tab is not the active one; its cross shows under the pointer.
    let tab = first.bar.tabs[1].rect;
    let at = pos2(tab.right() - 15.0, tab.center().y);
    let mut bar = Bar::default();
    run(&ctx, &tabs(), vec![], 800.0, &mut bar);
    let move_on = vec![Event::PointerMoved(at)];
    run(&ctx, &tabs(), move_on, 800.0, &mut bar);
    let click = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let action = run(
        &ctx,
        &tabs(),
        vec![click(true), click(false)],
        800.0,
        &mut bar,
    );
    assert_eq!(
        action,
        Some(Action::CloseTab(1)),
        "the first press on the cross closes the tab"
    );
}

#[test]
fn a_closed_tab_moves_the_rest_at_once_and_waits_with_the_width() {
    let ctx = context();
    let mut bar = Bar::default();
    let six = many(6, 0);
    run(&ctx, &six, vec![], 900.0, &mut bar);
    run(&ctx, &six, vec![], 900.0, &mut bar);
    let width = bar.tab_width;
    assert!(
        width > 90.0 && width < 180.0,
        "the strip is squished, so the width can grow: {width}"
    );
    let second = bar.tabs[1].rect.left();
    let third = bar.tabs[2].rect.left();
    bar.note_closed();
    // The middle tab is gone: the tabs close ranks at once, and the width waits.
    let five = many(5, 0);
    run(&ctx, &five, vec![], 900.0, &mut bar);
    assert_eq!(
        bar.tabs[1].rect.left(),
        second,
        "the tab after the closed one comes under the hand at once"
    );
    assert!(bar.tabs[1].rect.left() < third);
    assert_eq!(
        bar.tab_width, width,
        "the width waits for the hand to stop closing tabs"
    );
    // The hold ends on its own, and the room the closed tab left is taken.
    std::thread::sleep(std::time::Duration::from_millis(620));
    run(&ctx, &five, vec![], 900.0, &mut bar);
    assert!(
        bar.tab_width > width,
        "the tabs take the room after the hold: {} against {width}",
        bar.tab_width
    );
}

#[test]
fn a_bar_that_did_not_change_asks_for_no_frame() {
    let ctx = context();
    let mut bar = Bar::default();
    run(&ctx, &tabs(), vec![], 800.0, &mut bar);
    run(&ctx, &tabs(), vec![], 800.0, &mut bar);
    assert!(
        !ctx.has_requested_repaint(),
        "an idle bar must not ask for frame after frame"
    );
}

fn pinned_tabs() -> Vec<Tab> {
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

fn right_press(at: Pos2) -> Vec<Event> {
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::default(),
    };
    vec![Event::PointerMoved(at), button(true), button(false)]
}

#[test]
fn a_pinned_tab_carries_a_pin_icon_and_its_own_menu_opens_on_a_right_press() {
    let ctx = context();
    let tabs = pinned_tabs();
    let first = frame_with(&ctx, &tabs, vec![], 800.0);
    assert_eq!(first.bar.tabs[0].label, "1:work");
    assert!(
        !first.bar.tabs[0].label.contains('•'),
        "the old dot mark is gone: {}",
        first.bar.tabs[0].label
    );
    let pin = first.bar.tabs[0]
        .pin
        .expect("the pinned tab draws a pin icon");
    assert!(
        first.bar.tabs[0].rect.contains_rect(pin),
        "the pin icon sits inside the tab: {pin:?} in {:?}",
        first.bar.tabs[0].rect
    );
    assert!(first.bar.tabs[0].pinned);
    assert!(!first.bar.tabs[0].closable, "a pinned tab shows no cross");
    assert!(
        first.bar.tabs[1].pin.is_none(),
        "a plain tab has no pin icon"
    );
    let at = first.bar.tabs[0].rect.center();
    let mut bar = Bar::default();
    run(&ctx, &tabs, vec![], 800.0, &mut bar);
    let opened = run(&ctx, &tabs, right_press(at), 800.0, &mut bar);
    assert_eq!(opened, None, "a right press opens a menu, not an action");
    assert!(bar.menu.is_none(), "the bar's own window menu stays shut");
    assert!(
        bar.tab_menu.menu_rect().is_some(),
        "the tab's menu is drawn"
    );
    assert!(bar.menu_open());
}

#[test]
fn a_pinned_active_tab_shows_its_pin_and_no_close_cross() {
    let ctx = context();
    let tabs = vec![Tab {
        title: "work".to_string(),
        active: true,
        pinned: true,
        custom: true,
    }];
    let drawn = frame_with(&ctx, &tabs, vec![], 800.0);
    assert_eq!(drawn.bar.tabs[0].label, "1:work");
    assert!(drawn.bar.tabs[0].pin.is_some());
    assert!(
        !drawn.bar.tabs[0].closable,
        "even the active pinned tab has no cross"
    );
    assert!(
        !drawn
            .bar
            .hits
            .iter()
            .any(|(_, action)| matches!(action, Action::CloseTab(_))),
        "no close hit is drawn on a pinned tab"
    );
    let at = drawn.bar.tabs[0].rect.center();
    let hovered = frame_with(&ctx, &tabs, vec![Event::PointerMoved(at)], 800.0);
    assert!(!hovered.bar.tabs[0].closable);
    assert!(!hovered
        .bar
        .hits
        .iter()
        .any(|(_, action)| matches!(action, Action::CloseTab(_))));
}

#[test]
fn the_tab_menu_pins_duplicates_and_renames() {
    let ctx = context();
    let tabs = tabs();
    let mut bar = Bar::default();
    let click = |ctx: &Context, tabs: &[Tab], bar: &mut Bar, at: Pos2| -> Option<Action> {
        run(ctx, tabs, vec![Event::PointerMoved(at)], 800.0, bar);
        let down = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::default(),
        };
        run(ctx, tabs, vec![down], 800.0, bar);
        let up = Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        };
        run(ctx, tabs, vec![up], 800.0, bar)
    };
    let confirm = |ctx: &Context, tabs: &[Tab], bar: &mut Bar, row: usize, want: Action| {
        let at = bar.tab_menu.row_rects()[row].center();
        let got = click(ctx, tabs, bar, at);
        assert_eq!(got, Some(want));
    };
    run(&ctx, &tabs, vec![], 800.0, &mut bar);
    let at = bar.tabs[0].rect.center();
    run(&ctx, &tabs, right_press(at), 800.0, &mut bar);
    assert_eq!(bar.tab_menu.row_rects().len(), 3);
    // Duplicate is the third row.
    confirm(&ctx, &tabs, &mut bar, 2, Action::DuplicateTab(0));

    run(&ctx, &tabs, vec![], 800.0, &mut bar);
    run(&ctx, &tabs, right_press(at), 800.0, &mut bar);
    confirm(
        &ctx,
        &tabs,
        &mut bar,
        1,
        Action::PinTab {
            index: 0,
            pinned: true,
        },
    );

    run(&ctx, &tabs, vec![], 800.0, &mut bar);
    run(&ctx, &tabs, right_press(at), 800.0, &mut bar);
    let rename_row = bar.tab_menu.row_rects()[0].center();
    let opened = click(&ctx, &tabs, &mut bar, rename_row);
    assert_eq!(opened, None, "Rename opens the field and waits for a name");
    assert!(bar.renaming(), "the rename field has the keys");
    let typed = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
        events: vec![
            Event::Text("deploy".to_string()),
            Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    let mut action = None;
    let _ = ctx.run(typed, |ctx| {
        action = show(ctx, &theme(), &tabs, &mut bar, true);
    });
    assert_eq!(
        action,
        Some(Action::RenameTab {
            index: 0,
            name: Some("deploy".to_string())
        })
    );
    assert!(!bar.renaming());
}

#[test]
fn dragging_a_tab_to_another_slot_asks_for_a_reorder() {
    let ctx = context();
    let tabs = many(3, 0);
    let mut bar = Bar::default();
    run(&ctx, &tabs, vec![], 900.0, &mut bar);
    let from = bar.tabs[0].rect.center();
    let to = bar.tabs[2].rect.center();
    let down = |at: Pos2, pressed: bool| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(from), down(from, true)],
        900.0,
        &mut bar,
    );
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(pos2(from.x + 20.0, from.y))],
        900.0,
        &mut bar,
    );
    assert_eq!(bar.drag, Some(0), "the tab is being dragged");
    run(&ctx, &tabs, vec![Event::PointerMoved(to)], 900.0, &mut bar);
    let action = run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(to), down(to, false)],
        900.0,
        &mut bar,
    );
    assert_eq!(action, Some(Action::ReorderTab { from: 0, to: 2 }));
    assert!(bar.drag.is_none(), "the drag ended");
}

#[test]
fn a_dragged_tab_follows_the_pointer_and_tabs_move_out_of_its_way() {
    let ctx = context();
    let tabs = many(3, 0);
    let mut bar = Bar::default();
    run(&ctx, &tabs, vec![], 900.0, &mut bar);
    let first = bar.tabs[0].rect;
    let second = bar.tabs[1].rect;
    let pitch = second.left() - first.left();
    assert!(pitch > 0.0, "the tabs have a pitch");
    let from = first.center();
    let down = |at: Pos2, pressed: bool| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(from), down(from, true)],
        900.0,
        &mut bar,
    );
    let start = pos2(from.x + 20.0, from.y);
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(start)],
        900.0,
        &mut bar,
    );
    assert_eq!(bar.drag, Some(0), "the first tab is being dragged");
    // Move past the midpoint into the second slot: the second tab makes room.
    let over = pos2(start.x + pitch, from.y);
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(over)],
        900.0,
        &mut bar,
    );
    assert_eq!(bar.drop_at, Some(1), "the second slot is the target");
    assert!(
        bar.tabs[0].rect.left() > first.left() + pitch / 2.0,
        "the dragged tab follows the pointer: {:?}",
        bar.tabs[0].rect
    );
    assert!(
        (bar.tabs[1].rect.left() - first.left()).abs() < 0.01,
        "the second tab moved into the first slot: {:?}",
        bar.tabs[1].rect
    );
    // Carried far to the right, it stops at the window buttons.
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(pos2(2000.0, from.y))],
        900.0,
        &mut bar,
    );
    let buttons = 900.0 - 3.0 * 34.0;
    assert!(
        (bar.tabs[0].rect.right() - buttons).abs() < 0.01,
        "the tab stops at the window buttons: {:?}",
        bar.tabs[0].rect
    );
    // Carried far to the left, it stops at the logo.
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(pos2(-500.0, from.y))],
        900.0,
        &mut bar,
    );
    assert!(
        (bar.tabs[0].rect.left() - bar.strip.left()).abs() < 0.01,
        "the tab stops at the strip's left edge: {:?} against {:?}",
        bar.tabs[0].rect,
        bar.strip
    );
    let release = pos2(-500.0, from.y);
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(release), down(release, false)],
        900.0,
        &mut bar,
    );
    assert!(bar.drag.is_none(), "the drag ended");
}

#[test]
fn dragging_a_tab_stops_at_its_own_pinned_group() {
    let ctx = context();
    let tabs = vec![
        Tab {
            title: "a".to_string(),
            active: true,
            pinned: true,
            custom: true,
        },
        Tab {
            title: "b".to_string(),
            active: false,
            pinned: true,
            custom: true,
        },
        Tab {
            title: "c".to_string(),
            active: false,
            pinned: false,
            custom: false,
        },
        Tab {
            title: "d".to_string(),
            active: false,
            pinned: false,
            custom: false,
        },
    ];
    let mut bar = Bar::default();
    run(&ctx, &tabs, vec![], 900.0, &mut bar);
    let first = bar.tabs[0].rect;
    let last = bar.tabs[3].rect;
    let down = |at: Pos2, pressed: bool| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::default(),
    };
    let from = first.center();
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(from), down(from, true)],
        900.0,
        &mut bar,
    );
    let start = pos2(from.x + 20.0, from.y);
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(start)],
        900.0,
        &mut bar,
    );
    let far_right = pos2(last.center().x, from.y);
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(far_right)],
        900.0,
        &mut bar,
    );
    assert_eq!(
        bar.drop_at,
        Some(1),
        "a pinned tab stops at the end of the pinned group"
    );
    assert_eq!(bar.drag, Some(0));
    let unpinned = bar.tabs[2].rect.left();
    assert!(
        unpinned > first.left(),
        "the unpinned tabs did not move: {:?}",
        bar.tabs[2].rect
    );
    let release = far_right;
    run(
        &ctx,
        &tabs,
        vec![Event::PointerMoved(release), down(release, false)],
        900.0,
        &mut bar,
    );
    assert!(bar.drag.is_none());
}
