//! Pinned tabs: the pin icon, the hidden close cross and their own menu.

use egui::Event;
use trybit_terminal::ui::title_bar::{Action, Bar, Tab};

use super::{context, frame_with, pinned_tabs, right_press, run};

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
