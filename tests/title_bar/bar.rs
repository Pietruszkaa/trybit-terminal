//! The bar around the tabs: the logo, the window buttons, empty-bar presses and the
//! layout switches.

use egui::{pos2, vec2, Event, Modifiers, PointerButton, RawInput, Rect};
use trybit_terminal::ui::layout::{bar_height, grid_for, sidebar_width, status_height};
use trybit_terminal::ui::title_bar::{show, Action, Bar, HEIGHT};

use super::{centre, context, frame_with, press, tabs, theme};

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
        show(
            ctx,
            &theme(),
            &tabs(),
            &mut bar,
            false,
            false,
            trybit_terminal::config::SidebarSide::Right,
        );
    });
    assert_eq!(bar.logo, Rect::NOTHING, "no logo is drawn");
    assert!(
        bar.tabs[0].rect.left() < 20.0,
        "the first tab takes the logo's place: {:?}",
        bar.tabs[0].rect
    );
}

#[test]
fn the_settings_button_shows_only_when_the_sidebar_is_hidden() {
    let ctx = context();
    let mut bar = Bar::default();
    let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| {
            show(
                ctx,
                &theme(),
                &tabs(),
                &mut bar,
                true,
                true,
                trybit_terminal::config::SidebarSide::Right,
            );
        },
    );
    assert!(bar.settings.is_positive(), "the settings button is drawn");
    assert!(
        bar.strip.right() <= bar.settings.left(),
        "the tab strip clears the settings button: strip {:?}, button {:?}",
        bar.strip,
        bar.settings
    );
    let at = bar.settings.center();
    let mut action = None;
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(screen),
            events: press(at),
            ..Default::default()
        },
        |ctx| {
            action = show(
                ctx,
                &theme(),
                &tabs(),
                &mut bar,
                true,
                true,
                trybit_terminal::config::SidebarSide::Right,
            );
        },
    );
    assert_eq!(action, Some(Action::Settings));
    assert_eq!(bar.hit(at), Some(Action::Settings));

    // While the sidebar is shown, the button is not drawn and nothing answers at its place.
    let ctx = context();
    let mut bar = Bar::default();
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ctx| {
            show(
                ctx,
                &theme(),
                &tabs(),
                &mut bar,
                true,
                false,
                trybit_terminal::config::SidebarSide::Right,
            );
        },
    );
    assert_eq!(bar.settings, Rect::NOTHING);
    assert!(!bar
        .hits
        .iter()
        .any(|(_, action)| *action == Action::Settings));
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
