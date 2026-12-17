//! Tabs and splits are pure data, so these tests need no window and no pty.

use trybit_terminal::mux::{Axis, Close, Direction, Mux, Rect};

fn area() -> Rect {
    Rect::new(0, 1, 80, 23)
}

#[test]
fn a_new_window_has_one_tab_and_one_pane() {
    let mux = Mux::new(0);
    assert_eq!(mux.tabs().len(), 1);
    assert_eq!(mux.focused(), 0);
    assert_eq!(mux.panes(), vec![0]);
    assert_eq!(mux.active_tab().rects(area()), vec![(0, area())]);
}

#[test]
fn a_horizontal_split_spends_one_column_on_the_divider() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let rects = mux.active_tab().rects(area());
    assert_eq!(rects.len(), 2);
    let (first, second) = (rects[0].1, rects[1].1);
    assert_eq!(first.x, 0);
    assert_eq!(first.width, 40, "half of 79 usable columns, rounded up");
    assert_eq!(second.x, 41, "one column of divider after the first pane");
    assert_eq!(second.width, 39);
    assert_eq!(first.height, 23);
    assert_eq!(second.height, 23);
    assert_eq!(mux.focused(), 1, "the new pane takes the focus");
}

#[test]
fn a_vertical_split_spends_one_row_on_the_divider() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Vertical).expect("split");
    let rects = mux.active_tab().rects(area());
    let (first, second) = (rects[0].1, rects[1].1);
    assert_eq!(first.height, 11);
    assert_eq!(second.y, 13, "one row of divider after the first pane");
    assert_eq!(second.height, 11);
    assert_eq!(first.width, 80);
}

#[test]
fn nested_splits_stay_inside_the_area() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    mux.split(2, Axis::Vertical).expect("split the new pane");
    let rects = mux.active_tab().rects(area());
    assert_eq!(rects.len(), 3);
    for (pane, rect) in &rects {
        assert!(rect.width > 0 && rect.height > 0, "pane {pane} is empty");
        assert!(
            rect.x >= area().x && rect.y >= area().y,
            "pane {pane} starts outside"
        );
        assert!(
            rect.x + rect.width <= area().x + area().width,
            "pane {pane} runs past the right edge"
        );
        assert!(
            rect.y + rect.height <= area().y + area().height,
            "pane {pane} runs past the bottom edge"
        );
    }
    // No two panes share a cell.
    let mut seen = std::collections::HashSet::new();
    for (_, rect) in &rects {
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                assert!(seen.insert((x, y)), "cell {x},{y} is in two panes");
            }
        }
    }
}

#[test]
fn closing_the_last_pane_of_the_last_tab_asks_for_the_window_to_close() {
    let mut mux = Mux::new(0);
    assert_eq!(mux.close_focused(), Close::Window);
    assert_eq!(mux.tabs().len(), 1, "nothing was removed");
}

#[test]
fn closing_a_pane_keeps_the_other_one_and_moves_the_focus() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    assert_eq!(mux.close_focused(), Close::Pane(1));
    assert_eq!(mux.panes(), vec![0]);
    assert_eq!(mux.focused(), 0);
    assert_eq!(mux.active_tab().rects(area()), vec![(0, area())]);
}

#[test]
fn closing_the_only_pane_of_a_tab_removes_the_tab() {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    assert_eq!(mux.tabs().len(), 2);
    assert_eq!(mux.close_focused(), Close::Tab(1));
    assert_eq!(mux.tabs().len(), 1);
    assert_eq!(mux.active(), 0);
}

#[test]
fn focus_walks_the_panes_and_wraps() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    mux.split(2, Axis::Vertical).expect("split");
    assert_eq!(mux.focused(), 2);
    mux.focus_next();
    assert_eq!(mux.focused(), 0);
    mux.focus_previous();
    assert_eq!(mux.focused(), 2);
}

#[test]
fn focus_moves_towards_a_direction() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    assert_eq!(mux.focused(), 1, "the new pane is on the right");
    assert!(mux.focus_direction(Direction::Left, area()));
    assert_eq!(mux.focused(), 0);
    assert!(mux.focus_direction(Direction::Right, area()));
    assert_eq!(mux.focused(), 1);
    assert!(
        !mux.focus_direction(Direction::Right, area()),
        "there is nothing further right"
    );
}

#[test]
fn resizing_a_split_stays_within_its_limits() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    for _ in 0..40 {
        mux.resize_focused(0.05);
    }
    let rects = mux.active_tab().rects(area());
    assert!(rects[0].1.width >= 7, "the first pane keeps a tenth");
    assert!(rects[1].1.width >= 7, "the second pane keeps a tenth");
    for _ in 0..40 {
        mux.resize_focused(-0.05);
    }
    let rects = mux.active_tab().rects(area());
    assert!(rects[0].1.width >= 7);
    assert!(rects[1].1.width >= 7);
}

#[test]
fn tabs_can_be_selected_and_cycled() {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    mux.new_tab(2);
    assert_eq!(mux.active(), 2);
    mux.next_tab();
    assert_eq!(mux.active(), 0);
    mux.previous_tab();
    assert_eq!(mux.active(), 2);
    assert!(mux.select_tab(1));
    assert_eq!(mux.active(), 1);
    assert!(!mux.select_tab(9), "there is no tab 9");
}

#[test]
fn pane_numbers_are_handed_out_once() {
    let mut mux = Mux::new(0);
    assert_eq!(mux.next_pane(), 1);
    assert_eq!(mux.next_pane(), 2);
}

#[test]
fn closing_a_pane_that_is_not_focused_keeps_the_focus() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    mux.split(2, Axis::Vertical).expect("split");
    // The focus is pane 2; close pane 0 from the other side of the tree.
    assert_eq!(mux.close_pane(0), Some(Close::Pane(0)));
    assert_eq!(mux.focused(), 2, "the focus did not move");
    assert_eq!(mux.panes(), vec![1, 2]);
}

#[test]
fn closing_a_pane_that_held_the_focus_moves_it() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    assert_eq!(mux.focused(), 1);
    assert_eq!(mux.close_pane(1), Some(Close::Pane(1)));
    assert_eq!(mux.focused(), 0);
}

#[test]
fn closing_a_pane_by_number_in_another_tab() {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    // Tab 1 is active; close pane 0, which belongs to tab 0.
    assert_eq!(mux.close_pane(0), Some(Close::Tab(0)));
    assert_eq!(mux.tabs().len(), 1);
    assert_eq!(mux.focused(), 1, "the remaining tab keeps its pane");
}

#[test]
fn closing_a_pane_that_does_not_exist_does_nothing() {
    let mut mux = Mux::new(0);
    assert_eq!(mux.close_pane(99), None);
    assert_eq!(mux.panes(), vec![0]);
}

fn rect_of(mux: &Mux, pane: u64) -> Rect {
    mux.active_tab()
        .rects(area())
        .into_iter()
        .find(|(id, _)| *id == pane)
        .map(|(_, rect)| rect)
        .unwrap_or_else(|| panic!("pane {pane} is in the tab"))
}

#[test]
fn a_split_on_a_side_puts_the_new_pane_there() {
    use trybit_terminal::mux::Side;
    // Right: the old pane stays where it was and the new one takes the columns after it.
    let mut mux = Mux::new(0);
    mux.split_side(1, Side::Right).expect("split right");
    assert_eq!(mux.focused(), 1, "the new pane takes the focus");
    assert_eq!(rect_of(&mux, 0).x, 0);
    assert_eq!(rect_of(&mux, 1).x, 41);
    assert_eq!(rect_of(&mux, 1).width, 39);
    // Left: the new pane takes the left half and the old pane moves right.
    let mut mux = Mux::new(0);
    mux.split_side(1, Side::Left).expect("split left");
    assert_eq!(mux.focused(), 1);
    assert_eq!(rect_of(&mux, 1).x, 0);
    assert_eq!(rect_of(&mux, 1).width, 40);
    assert_eq!(rect_of(&mux, 0).x, 41);
    // Down: the new pane takes the rows after the old one, full width.
    let mut mux = Mux::new(0);
    mux.split_side(1, Side::Down).expect("split down");
    assert_eq!(mux.focused(), 1);
    assert_eq!(rect_of(&mux, 0).y, 1);
    assert_eq!(rect_of(&mux, 1).y, 13);
    assert_eq!(rect_of(&mux, 1).width, 80);
    // Up: the new pane takes the top rows and the old pane moves down.
    let mut mux = Mux::new(0);
    mux.split_side(1, Side::Up).expect("split up");
    assert_eq!(mux.focused(), 1);
    assert_eq!(rect_of(&mux, 1).y, 1);
    assert_eq!(rect_of(&mux, 1).height, 11);
    assert_eq!(rect_of(&mux, 0).y, 13);
    assert_eq!(rect_of(&mux, 0).height, 11);
}

#[test]
fn focus_moves_to_a_pressed_pane() {
    use trybit_terminal::mux::Side;
    let mut mux = Mux::new(0);
    mux.split_side(1, Side::Left).expect("split");
    assert_eq!(mux.focused(), 1);
    assert!(mux.focus_pane(0), "the other pane takes the focus");
    assert_eq!(mux.focused(), 0);
    assert!(!mux.focus_pane(0), "the focused pane keeps the focus");
    assert!(!mux.focus_pane(9), "a pane the tab lacks takes no focus");
    assert_eq!(mux.focused(), 0);
}

#[test]
fn a_custom_tab_name_is_trimmed_and_can_be_cleared() {
    let mut mux = Mux::new(0);
    assert!(mux.rename_tab(0, Some("  work  ".to_string())));
    assert_eq!(mux.tabs()[0].name.as_deref(), Some("work"));
    assert!(
        !mux.rename_tab(0, Some("work".to_string())),
        "the same name"
    );
    assert!(mux.rename_tab(0, Some("   ".to_string())));
    assert_eq!(mux.tabs()[0].name, None, "a blank name returns the default");
    assert!(!mux.rename_tab(9, Some("gone".to_string())));
}

#[test]
fn pinned_tabs_sit_at_the_front_and_reorder_only_among_themselves() {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    mux.new_tab(2);
    // Pin tab 1 (pane 1): it moves to the front and keeps the focus.
    assert!(mux.set_pinned(1, true));
    assert_eq!(mux.tabs()[0].panes(), vec![1]);
    assert!(mux.tabs()[0].pinned);
    assert_eq!(mux.focused(), 2, "the active tab is still the active one");
    // Pin the active tab (pane 2): it joins the pinned group after pane 1.
    assert!(mux.set_pinned(2, true));
    let order: Vec<u64> = mux.tabs().iter().map(|tab| tab.panes()[0]).collect();
    assert_eq!(order, vec![1, 2, 0]);
    // Pinned tabs reorder among the pinned group.
    assert!(mux.reorder_tab(0, 1));
    let order: Vec<u64> = mux.tabs().iter().map(|tab| tab.panes()[0]).collect();
    assert_eq!(order, vec![2, 1, 0]);
    // An unpinned tab cannot be dragged into the pinned group.
    assert!(
        !mux.reorder_tab(2, 0),
        "a single unpinned tab clamps in place"
    );
    assert_eq!(mux.tabs()[2].panes(), vec![0]);
    // Unpinning puts the tab after the pinned group, and the focus follows.
    assert!(mux.set_pinned(1, false));
    let order: Vec<u64> = mux.tabs().iter().map(|tab| tab.panes()[0]).collect();
    assert_eq!(order, vec![2, 1, 0]);
    assert!(mux.tabs()[0].pinned);
    assert!(!mux.tabs()[1].pinned);
    assert!(!mux.tabs()[2].pinned);
}

#[test]
fn unpinned_tabs_reorder_within_their_own_group() {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    mux.new_tab(2);
    mux.new_tab(3);
    assert!(mux.set_pinned(2, true), "pane 2 moves to the front");
    let order: Vec<u64> = mux.tabs().iter().map(|tab| tab.panes()[0]).collect();
    assert_eq!(order, vec![2, 0, 1, 3]);
    assert!(mux.reorder_tab(1, 3));
    let order: Vec<u64> = mux.tabs().iter().map(|tab| tab.panes()[0]).collect();
    assert_eq!(order, vec![2, 1, 3, 0]);
    assert_eq!(mux.focused(), 3, "the active pane keeps the focus");
    // Dragging an unpinned tab above the pinned one lands at the group's start.
    assert!(mux.reorder_tab(3, 0));
    let order: Vec<u64> = mux.tabs().iter().map(|tab| tab.panes()[0]).collect();
    assert_eq!(order, vec![2, 0, 1, 3]);
}

#[test]
fn duplicating_a_tab_copies_its_layout_name_and_pin() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    mux.resize_focused(0.2);
    mux.rename_tab(0, Some("work".to_string()));
    mux.set_pinned(0, true);
    let before = mux.tabs()[0].clone();
    let new_index = mux.duplicate_tab(0).expect("a copy");
    assert_eq!(new_index, 1);
    assert_eq!(mux.active(), 1);
    let copy = mux.tabs()[1].clone();
    assert_eq!(copy.name.as_deref(), Some("work"));
    assert!(copy.pinned);
    assert_eq!(copy.panes().len(), 2);
    let old: Vec<u64> = before.panes();
    let fresh: Vec<u64> = copy.panes();
    assert!(fresh.iter().all(|pane| !old.contains(pane)), "new pane ids");
    assert_eq!(copy.focus, fresh[1], "the focused pane is copied too");
    let geometry = |tab: &trybit_terminal::mux::Tab| -> Vec<Rect> {
        tab.rects(area())
            .into_iter()
            .map(|(_, rect)| rect)
            .collect()
    };
    assert_eq!(geometry(&copy), geometry(&before), "same split and ratio");
    assert_eq!(mux.next_pane(), 4, "fresh numbers are never reused");
}

#[test]
fn restoring_tabs_puts_pinned_tabs_first_and_keeps_the_active_pane() {
    use trybit_terminal::mux::{Node, Tab};
    let tabs = vec![
        Tab {
            root: Node::Leaf(4),
            focus: 4,
            name: None,
            pinned: false,
        },
        Tab {
            root: Node::Leaf(7),
            focus: 7,
            name: Some("pinned".to_string()),
            pinned: true,
        },
        Tab {
            root: Node::Leaf(9),
            focus: 9,
            name: None,
            pinned: false,
        },
    ];
    let mut mux = Mux::restore(tabs, 0).expect("a restored window");
    let order: Vec<u64> = mux.tabs().iter().map(|tab| tab.panes()[0]).collect();
    assert_eq!(order, vec![7, 4, 9]);
    assert_eq!(mux.focused(), 4, "the active tab's pane stays focused");
    assert_eq!(mux.active(), 1);
    assert_eq!(mux.next_pane(), 10);
    assert!(Mux::restore(Vec::new(), 0).is_none());
    let bad = vec![Tab {
        root: Node::Leaf(1),
        focus: 2,
        name: None,
        pinned: false,
    }];
    assert!(Mux::restore(bad, 0).is_none(), "focus outside the tab");
}

#[test]
fn a_pinned_tab_refuses_close_requests_but_its_split_can_lose_a_pane() {
    let mut mux = Mux::new(0);
    assert!(mux.set_pinned(0, true));
    assert!(mux.tab_is_pinned(0));
    assert_eq!(
        mux.close_focused_requested(),
        None,
        "a pinned single pane stays open"
    );
    assert_eq!(mux.tabs().len(), 1);
    assert_eq!(mux.panes(), vec![0]);
    mux.split(1, Axis::Horizontal).expect("split");
    assert_eq!(
        mux.close_focused_requested(),
        Some(Close::Pane(1)),
        "a split pane closes, and the pinned tab stays open"
    );
    assert_eq!(mux.panes(), vec![0]);
    assert!(mux.tabs()[0].pinned);
}
