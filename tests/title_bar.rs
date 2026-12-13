//! The title bar: the logo, the tabs, the cross and the new-tab button, and what a click
//! on each of them does. No window is needed.

use trybit_terminal::mux::Mux;
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::title_bar::{Action, Bar};

fn theme() -> Theme {
    Theme::default()
}

fn two_tabs() -> Mux {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    mux
}

fn bar(width: u16) -> Bar {
    Bar::new(&two_tabs(), width, &theme(), |_pane| "sh".to_string())
}

fn line(row: &[trybit_terminal::emulator::Cell]) -> String {
    row.iter().map(|cell| cell.ch).collect()
}

#[test]
fn the_bar_carries_the_logo_the_tabs_and_the_new_tab_button() {
    let text = line(&bar(40).row());
    assert_eq!(
        text,
        format!("{}{}+", " ●●● 1:sh 2:sh× ", " ".repeat(23)),
        "the bar reads {text:?}"
    );
    assert_eq!(
        text.chars().count(),
        40,
        "the bar is exactly as wide as the window"
    );
}

#[test]
fn a_click_on_a_tab_picks_it() {
    // Column 5 starts the first label, column 10 the second.
    assert_eq!(bar(40).hit(5), Some(Action::FocusTab(0)));
    assert_eq!(bar(40).hit(10), Some(Action::FocusTab(1)));
}

#[test]
fn a_click_on_the_cross_closes_that_tab() {
    // The cross follows the label of the active tab only, at column 14 here.
    assert_eq!(bar(40).hit(14), Some(Action::CloseTab(1)));
}

#[test]
fn a_click_on_the_button_at_the_right_end_asks_for_a_new_tab() {
    assert_eq!(bar(40).hit(39), Some(Action::NewTab));
    assert_eq!(bar(20).hit(19), Some(Action::NewTab));
}

#[test]
fn a_click_on_the_empty_part_of_the_bar_does_nothing() {
    assert_eq!(bar(40).hit(25), None, "the bar is not a button");
    assert_eq!(bar(40).hit(0), None, "the logo is not a button");
}

#[test]
fn a_long_title_is_cut_and_the_cross_goes_with_it() {
    let mux = two_tabs();
    let wide = Bar::new(&mux, 20, &theme(), |_pane| {
        "a very long title indeed".to_string()
    });
    let text = line(&wide.row());
    assert_eq!(text.chars().count(), 20, "a narrow bar still fills its row");
    assert!(text.ends_with('+'), "the button never moves: {text:?}");
    assert!(
        !text.contains('×'),
        "half a label is no place for a button: {text:?}"
    );
}

#[test]
fn a_tab_without_a_title_shows_the_fallback_word() {
    let mux = Mux::new(0);
    let bar = Bar::new(&mux, 20, &theme(), |_pane| String::new());
    let text = line(&bar.row());
    assert!(text.contains("1:shell"), "the tab reads {text:?}");
}
