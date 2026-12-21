//! The composed grid: the panes, the dividers and the cursor. These tests need no
//! window; one of them also writes a picture to look at. The title bar is not here: it is
//! drawn with egui above the grid, and `tests/title_bar/` covers it.

use trybit_terminal::app::compose::{
    compose, compose_with_cursor, compose_with_cursor_into, pane_area, PaneCursor, PaneView,
};
use trybit_terminal::emulator::{Cell, CursorShape, Emulator, Geometry, Policy};
use trybit_terminal::mux::{Axis, Mux};
use trybit_terminal::render::offscreen::{write_png, Offscreen};
use trybit_terminal::theme::Theme;
use trybit_terminal::ui::layout;

fn theme() -> Theme {
    Theme::default()
}

fn cells(text: &str, rows: usize, cols: usize) -> Vec<Vec<Cell>> {
    let mut emulator = Emulator::new(Geometry::cells(rows, cols), Policy::default());
    emulator.feed(text.as_bytes());
    emulator.visible_cells()
}

fn view(text: &str, cursor: Option<(usize, usize)>) -> PaneView {
    PaneView {
        cells: cells(text, 24, 80),
        cursor,
    }
}

fn line(screen: &[Vec<Cell>], row: usize) -> String {
    screen[row].iter().map(|cell| cell.ch).collect()
}

#[test]
fn the_focused_pane_has_its_own_rectangle() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let rects = mux.active_tab().rects(pane_area((80, 24)));
    let (_, rect) = rects
        .iter()
        .find(|(pane, _)| *pane == mux.focused())
        .expect("the focused pane");
    // The divider takes a column of its own, so the right pane starts after it.
    assert_eq!((rect.x, rect.y, rect.width, rect.height), (41, 0, 39, 24));
    // A 9 by 20 pixel cell, a 4 pixel margin and a 34 point bar, at scale 2: the marker
    // sits on the focused pane in logical points.
    let (x, y, width, height) = layout::pane_points(*rect, (4, 34 + 4), (9, 20), 2.0);
    assert_eq!((x, y, width, height), (186.5, 19.0, 175.5, 240.0));
}

#[test]
fn the_grid_is_only_the_terminal_from_the_first_cell() {
    let mux = Mux::new(0);
    let screen = compose(&mux, (40, 10), &theme(), |_pane| {
        Some(view("pane text", None))
    });
    assert_eq!(line(&screen, 0), format!("pane text{}", " ".repeat(31)));
    assert_eq!(pane_area((40, 10)).y, 0, "no row is reserved for a bar");
    assert_eq!(pane_area((40, 10)).height, 10);
}

#[test]
fn a_split_draws_both_panes_and_a_divider_between_them() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let screen = compose(&mux, (41, 10), &theme(), |pane| {
        Some(view(&format!("pane-{pane}"), None))
    });
    let first = line(&screen, 0);
    assert!(
        first.starts_with("pane-0"),
        "the first pane is on the left: {first:?}"
    );
    assert!(
        first[21..].starts_with("pane-1"),
        "the second pane starts after the divider: {first:?}"
    );
    let divider = &screen[0][20];
    assert_eq!(divider.ch, ' ');
    assert_eq!(
        divider.bg,
        theme().ui.border,
        "the divider takes the border token"
    );
}

#[test]
fn the_cursor_of_the_focused_pane_is_reversed() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let screen = compose(&mux, (41, 10), &theme(), |_pane| {
        Some(view("abc", Some((1, 0))))
    });
    // Pane 1 has the focus and starts at column 21.
    let cursor = &screen[0][22];
    assert_eq!(cursor.ch, 'b');
    // The pane's own cell keeps its colours, so the cursor is the only swap.
    let plain = &screen[0][21];
    assert_eq!(plain.ch, 'a');
    assert_eq!(
        cursor.bg, plain.fg,
        "the cursor paints the text colour as its background"
    );
    assert_eq!(cursor.fg, plain.bg);
}

#[test]
fn a_bar_cursor_marks_the_cell_without_swapping_its_colours() {
    let mux = Mux::new(0);
    let theme = theme();
    let screen = compose_with_cursor(&mux, (40, 10), &theme, CursorShape::Bar, |_pane| {
        Some(view("abc", Some((1, 0))))
    });
    let cursor = &screen[0][1];
    assert_eq!(cursor.ch, 'b');
    assert_eq!(cursor.cursor.map(|mark| mark.shape), Some(CursorShape::Bar));
    assert_eq!(
        cursor.cursor.map(|mark| mark.colour),
        Some(theme.terminal.cursor)
    );
    assert_eq!(cursor.fg, screen[0][0].fg, "the text keeps its colour");
    assert_eq!(cursor.bg, screen[0][0].bg, "the background is not swapped");
}

#[test]
fn a_two_by_two_layout_renders_to_a_picture() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    mux.split(2, Axis::Vertical).expect("split the right pane");
    mux.split(3, Axis::Vertical).expect("split the left pane");
    let screen = compose(&mux, (80, 24), &theme(), |pane| {
        Some(view(
            &format!("pane {pane}\r\nsecond line of pane {pane}"),
            Some((0, 1)),
        ))
    });
    let mut offscreen =
        Offscreen::new_grid(80, 24, theme().terminal.background).expect("offscreen renderer");
    let (width, height) = offscreen.size();
    let pixels = render_all(&mut offscreen, &screen);
    let path = std::path::Path::new("target/compose-check.png");
    write_png(path, width, height, &pixels).expect("the picture must be written");
    assert!(path.exists());
}

#[test]
fn both_themes_render_to_a_picture() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let mut shots = Vec::new();
    for name in ["dark", "light"] {
        let theme = Theme::builtin(name).expect("a built-in theme");
        let screen = compose(&mux, (80, 24), &theme, |pane| {
            Some(view(&format!("pane {pane}\r\nfor {name}"), Some((0, 1))))
        });
        let mut offscreen =
            Offscreen::new_grid(80, 24, theme.terminal.background).expect("offscreen renderer");
        let (width, height) = offscreen.size();
        let pixels = render_all(&mut offscreen, &screen);
        let path = std::path::PathBuf::from(format!("target/compose-{name}.png"));
        write_png(&path, width, height, &pixels).expect("the picture must be written");
        assert!(path.exists(), "{} must exist", path.display());
        shots.push(pixels);
    }
    assert_ne!(
        shots[0], shots[1],
        "the two themes must not draw the same pixels"
    );
}

/// Renders until the atlas has rasterised every character on the screen: new text is
/// drawn over several frames.
fn render_all(offscreen: &mut Offscreen, screen: &[Vec<Cell>]) -> Vec<u8> {
    loop {
        let pixels = offscreen.render(screen).expect("the frame must render");
        if !offscreen.pending() {
            return pixels;
        }
    }
}

#[test]
fn the_reused_buffers_match_the_allocating_compose() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let theme = theme();
    let expected = compose_with_cursor(&mux, (41, 10), &theme, CursorShape::Bar, |pane| {
        Some(view(&format!("pane-{pane}"), Some((1, 1))))
    });
    let mut screen = Vec::new();
    let mut scratch = Vec::new();
    for _ in 0..2 {
        compose_with_cursor_into(
            &mux,
            (41, 10),
            &theme,
            CursorShape::Bar,
            &mut screen,
            &mut scratch,
            |pane, cells| {
                let pane_view = view(&format!("pane-{pane}"), Some((1, 1)));
                *cells = pane_view.cells;
                Some(PaneCursor {
                    cursor: pane_view.cursor,
                })
            },
        );
        assert_eq!(screen, expected, "reused buffers match a fresh compose");
    }

    // A smaller grid leaves no stale rows or columns in the reused screen.
    let single = Mux::new(0);
    compose_with_cursor_into(
        &single,
        (10, 4),
        &theme,
        CursorShape::Block,
        &mut screen,
        &mut scratch,
        |_pane, cells| {
            let pane_view = view("x", None);
            *cells = pane_view.cells;
            Some(PaneCursor { cursor: None })
        },
    );
    assert_eq!(screen.len(), 4);
    assert!(screen.iter().all(|line| line.len() == 10));
}

#[test]
fn a_point_picks_the_pane_it_lands_in() {
    use trybit_terminal::mux::{Mux, Rect, Side};
    use trybit_terminal::ui::layout::pane_at;
    let mut mux = Mux::new(0);
    mux.split_side(1, Side::Right).expect("split");
    let rects = mux.active_tab().rects(Rect::new(0, 0, 80, 24));
    let origin = (4, 38);
    let cell = (9, 20);
    let y = 38.0 + 5.0 * 20.0;
    // Pane 0 holds columns 0 to 39; the divider is column 40; pane 1 starts at column 41.
    let left = 4.0 + 20.0 * 9.0;
    let divider = 4.0 + 40.0 * 9.0 + 4.5;
    let right = 4.0 + 60.0 * 9.0;
    assert_eq!(pane_at(&rects, origin, cell, left, y), Some(0));
    assert_eq!(pane_at(&rects, origin, cell, right, y), Some(1));
    assert_eq!(
        pane_at(&rects, origin, cell, divider, y),
        None,
        "the divider belongs to neither pane"
    );
    assert_eq!(
        pane_at(&rects, origin, cell, left, 4.0),
        None,
        "the title bar is no pane"
    );
}
