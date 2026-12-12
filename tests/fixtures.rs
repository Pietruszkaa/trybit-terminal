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
fn cells_carry_their_colours() {
    let bytes = fs::read("tests/fixtures/02-sgr-colour.vt").expect("fixture must exist");
    let mut emulator = Emulator::new(Geometry::default(), Policy::default());
    emulator.feed(&bytes);
    let (default_fg, default_bg) = emulator.default_colours();
    let cells = emulator.visible_cells();

    let plain = &cells[0][0];
    assert_eq!(plain.ch, 'p');
    assert_eq!(plain.fg, default_fg, "plain text keeps the default colour");
    assert_eq!(plain.bg, default_bg);

    // Line 2 starts with SGR 1;31: bold red on the default background.
    let red = &cells[1][0];
    assert_eq!(red.ch, 'b');
    assert_ne!(red.fg, default_fg, "red is not the default colour");
    assert!(
        red.fg.r > red.fg.g && red.fg.r > red.fg.b,
        "it is red: {red:?}"
    );
    assert_eq!(red.bg, default_bg);

    // "256-colour" starts at column 27 and carries a true palette colour.
    let orange = &cells[1][27];
    assert_eq!(orange.ch, '2');
    assert_ne!(orange.fg, default_fg);
    assert_eq!(orange.bg, default_bg);

    // Line 3 is reverse video: the pair is swapped until SGR 27 at column 14.
    let reversed = &cells[2][0];
    assert_eq!(reversed.ch, 'r');
    assert_eq!(
        reversed.fg, default_bg,
        "reverse video paints the text as the background colour"
    );
    assert_eq!(reversed.bg, default_fg);
    let normal_again = &cells[2][14];
    assert_eq!(normal_again.ch, 'b');
    assert_eq!(normal_again.fg, default_fg);
    assert_eq!(normal_again.bg, default_bg);
}

#[test]
fn attributes_reach_the_cells() {
    let bytes = fs::read("tests/fixtures/07-attributes.vt").expect("fixture must exist");
    let mut emulator = Emulator::new(Geometry::default(), Policy::default());
    emulator.feed(&bytes);
    let cells = emulator.visible_cells();
    let row = &cells[0];

    let plain = &row[0];
    assert_eq!(plain.ch, 'p');
    assert!(!plain.bold && !plain.italic && !plain.underline);

    let bold = &row[7];
    assert_eq!(bold.ch, 'b');
    assert!(bold.bold && !bold.italic && !bold.underline);

    let italic = &row[13];
    assert_eq!(italic.ch, 'i');
    assert!(italic.italic && !italic.bold && !italic.underline);

    let underline = &row[21];
    assert_eq!(underline.ch, 'u');
    assert!(underline.underline && !underline.bold && !underline.italic);

    let all = &row[32];
    assert_eq!(all.ch, 'a');
    assert!(all.bold && all.italic && all.underline);

    let end = &row[43];
    assert_eq!(end.ch, 'e');
    assert!(
        !end.bold && !end.italic && !end.underline,
        "SGR 0 clears everything"
    );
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
