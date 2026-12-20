//! The tabs themselves: colours, hover, clicks, the close cross and their labels.

use egui::{pos2, Event, Modifiers, PointerButton};
use trybit_terminal::ui::material::roles::{self, State};
use trybit_terminal::ui::title_bar::{Action, Bar, Tab, HEIGHT};

use super::{centre, context, frame_with, press, run, tabs, theme};

#[test]
fn the_active_tab_carries_the_accent_and_the_others_take_the_secondary_surface() {
    let ctx = context();
    let drawn = frame_with(&ctx, &tabs(), vec![], 800.0);
    let theme = theme();
    let roles = roles::Roles::of(&theme);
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
    assert_eq!(
        first.fill,
        egui::Color32::from_rgb(
            roles.surface_container.r,
            roles.surface_container.g,
            roles.surface_container.b
        ),
        "an inactive tab takes the secondary surface, not the bar's own fill"
    );
    assert_ne!(
        first.fill,
        egui::Color32::from_rgb(theme.ui.surface.r, theme.ui.surface.g, theme.ui.surface.b)
    );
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
    let roles = roles::Roles::of(&theme);
    let expected = roles::state_layer(roles.surface_container, roles.on_surface, State::Hovered);
    assert_eq!(
        hovered.bar.tabs[0].fill,
        egui::Color32::from_rgb(expected.r, expected.g, expected.b),
        "a hovered tab layers the surface ink over the bar"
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
