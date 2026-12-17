//! Dragging tabs: reorder on release, following the pointer and pinned-group limits.

use egui::{pos2, Event, Modifiers, PointerButton};
use trybit_terminal::ui::title_bar::{Action, Bar, Tab};

use super::{context, many, run};

#[test]
fn dragging_a_tab_to_another_slot_asks_for_a_reorder() {
    let ctx = context();
    let tabs = many(3, 0);
    let mut bar = Bar::default();
    run(&ctx, &tabs, vec![], 900.0, &mut bar);
    let from = bar.tabs[0].rect.center();
    let to = bar.tabs[2].rect.center();
    let down = |at: egui::Pos2, pressed: bool| Event::PointerButton {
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
    let down = |at: egui::Pos2, pressed: bool| Event::PointerButton {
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
    let down = |at: egui::Pos2, pressed: bool| Event::PointerButton {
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
