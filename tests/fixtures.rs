//! The fixtures are the phase 2 contract: the adapter must turn these bytes into these screens.

use std::fs;

use trybit_terminal::emulator::{Emulator, Geometry, Policy};

fn screen(name: &str) -> (Vec<String>, usize) {
    let path = format!("tests/fixtures/{name}");
    let bytes = fs::read(&path).expect("fixture must exist");
    let mut emulator = Emulator::new(Geometry::default(), Policy::default());
    emulator.feed(&bytes);
    (emulator.visible_lines(), emulator.scrollback_rows())
}

#[test]
fn plain_text_keeps_its_lines_in_order() {
    let (lines, scrollback) = screen("01-plain-text.vt");
    assert_eq!(lines[0], "hello world");
    assert_eq!(lines[1], "second line");
    assert_eq!(
        lines[2],
        "a third line with text that is longer than the previous ones"
    );
    assert_eq!(lines.len(), 24);
    assert_eq!(scrollback, 0);
}

#[test]
fn sgr_attributes_do_not_change_the_text() {
    let (lines, _) = screen("02-sgr-colour.vt");
    assert_eq!(lines[0], "plain text with no attributes");
    assert_eq!(lines[1], "bold red and underline and 256-colour");
    assert_eq!(lines[2], "reverse video back to normal");
}

#[test]
fn cursor_moves_and_erase_apply() {
    let (lines, _) = screen("03-cursor-and-erase.vt");
    assert_eq!(lines[0], "", "line 1 was erased");
    assert_eq!(lines[1], "ABCDXYGHIJ", "XY overwrote EF at row 2, column 5");
    assert_eq!(lines[2], "1234567890");
}

#[test]
fn leaving_the_alt_screen_restores_the_primary_one() {
    let (lines, _) = screen("04-alt-screen.vt");
    assert_eq!(lines[0], "before the alt screen");
    assert_eq!(lines[1], "back on the primary screen");
    assert!(lines.iter().all(|line| !line.contains("ALT SCREEN")));
}

#[test]
fn wide_and_combining_characters_survive() {
    let (lines, _) = screen("05-wide-and-combining.vt");
    assert_eq!(lines[0], "wide: 日本語 ok");
    assert_eq!(lines[1], "combining: e\u{301} and a\u{308}");
    assert_eq!(lines[2], "fullwidth: ＡＢＣ 123");
}

#[test]
fn scrolling_keeps_the_tail_and_counts_the_scrollback() {
    let (lines, scrollback) = screen("06-scrollback.vt");
    assert_eq!(lines[0], "scrollback line 018");
    assert_eq!(lines[22], "scrollback line 040");
    assert_eq!(scrollback, 17);
}
