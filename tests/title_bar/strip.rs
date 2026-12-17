//! The tab strip's width, scrolling, close hold and idle behavior.

use egui::{vec2, Event, Modifiers, MouseWheelUnit};
use trybit_terminal::ui::title_bar::Bar;

use super::{context, frame_with, many, run, tabs, Frame};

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
