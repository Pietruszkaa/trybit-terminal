//! The composed grid: the tab bar, the panes, the dividers and the cursor. These
//! tests need no window; one of them also writes a picture to look at.

use trybit_terminal::app::compose::{compose, pane_area, PaneView};
use trybit_terminal::emulator::{Cell, Colour, Emulator, Geometry, Policy};
use trybit_terminal::mux::{Axis, Mux};
use trybit_terminal::render::offscreen::{write_png, Offscreen};

const FOREGROUND: Colour = Colour {
    r: 220,
    g: 220,
    b: 220,
};
const BACKGROUND: Colour = Colour { r: 0, g: 0, b: 0 };

fn cells(text: &str, rows: usize, cols: usize) -> Vec<Vec<Cell>> {
    let mut emulator = Emulator::new(Geometry::cells(rows, cols), Policy::default());
    emulator.feed(text.as_bytes());
    emulator.visible_cells()
}

fn view(text: &str, title: &str, cursor: Option<(usize, usize)>) -> PaneView {
    PaneView {
        cells: cells(text, 24, 80),
        cursor,
        title: title.to_string(),
    }
}

fn line(screen: &[Vec<Cell>], row: usize) -> String {
    screen[row].iter().map(|cell| cell.ch).collect()
}

#[test]
fn the_tab_bar_shows_every_tab_and_reverses_the_active_one() {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    let screen = compose(&mux, (40, 10), (FOREGROUND, BACKGROUND), |_pane| {
        Some(view("", "sh", None))
    });
    let bar = line(&screen, 0);
    assert!(bar.starts_with(" 1:sh  2:sh "), "the bar reads {bar:?}");
    // The active tab is tab 2, so its cells are reversed. Each label is six cells.
    let active = &screen[0][7];
    assert_eq!(active.ch, '2');
    assert_eq!(active.fg, BACKGROUND);
    assert_eq!(active.bg, FOREGROUND);
    let inactive = &screen[0][1];
    assert_eq!(inactive.ch, '1');
    assert_eq!(inactive.fg, FOREGROUND);
    assert_eq!(inactive.bg, BACKGROUND);
}

#[test]
fn a_split_draws_both_panes_and_a_divider_between_them() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let screen = compose(&mux, (41, 10), (FOREGROUND, BACKGROUND), |pane| {
        Some(view(&format!("pane-{pane}"), "sh", None))
    });
    let area = pane_area((41, 10));
    assert_eq!(area.y, 1, "the panes start below the tab bar");
    let first = line(&screen, 1);
    assert!(
        first.starts_with("pane-0"),
        "the first pane is on the left: {first:?}"
    );
    assert!(
        first[21..].starts_with("pane-1"),
        "the second pane starts after the divider: {first:?}"
    );
    let divider = &screen[1][20];
    assert_eq!(divider.ch, ' ');
    assert_eq!(
        divider.bg,
        Colour {
            r: 110,
            g: 110,
            b: 110
        },
        "the divider is halfway between the two colours"
    );
}

#[test]
fn the_cursor_of_the_focused_pane_is_reversed() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let screen = compose(&mux, (41, 10), (FOREGROUND, BACKGROUND), |_pane| {
        Some(view("abc", "sh", Some((1, 0))))
    });
    // Pane 1 has the focus and starts at column 21.
    let cursor = &screen[1][22];
    assert_eq!(cursor.ch, 'b');
    // The pane's own cell keeps its colours, so the cursor is the only swap.
    let plain = &screen[1][21];
    assert_eq!(plain.ch, 'a');
    assert_eq!(
        cursor.bg, plain.fg,
        "the cursor paints the text colour as its background"
    );
    assert_eq!(cursor.fg, plain.bg);
}

#[test]
fn a_two_by_two_layout_renders_to_a_picture() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    mux.split(2, Axis::Vertical).expect("split the right pane");
    mux.split(3, Axis::Vertical).expect("split the left pane");
    let screen = compose(&mux, (80, 24), (FOREGROUND, BACKGROUND), |pane| {
        Some(view(
            &format!("pane {pane}\r\nsecond line of pane {pane}"),
            "sh",
            Some((0, 1)),
        ))
    });
    let mut offscreen = Offscreen::new_grid(80, 24, BACKGROUND).expect("offscreen renderer");
    let (width, height) = offscreen.size();
    let pixels = offscreen.render(&screen).expect("the frame must render");
    let path = std::path::Path::new("target/compose-check.png");
    write_png(path, width, height, &pixels).expect("the picture must be written");
    assert!(path.exists());
}
