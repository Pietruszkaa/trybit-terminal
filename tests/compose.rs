//! The composed grid: the tab bar, the panes, the dividers and the cursor. These
//! tests need no window; one of them also writes a picture to look at.

use trybit_terminal::app::compose::{compose, pane_area, PaneView};
use trybit_terminal::emulator::{Cell, Emulator, Geometry, Policy};
use trybit_terminal::mux::{Axis, Mux};
use trybit_terminal::render::offscreen::{write_png, Offscreen};
use trybit_terminal::theme::Theme;

fn theme() -> Theme {
    Theme::default()
}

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
    let screen = compose(&mux, (40, 10), &theme(), true, |_pane| {
        Some(view("", "sh", None))
    });
    let bar = line(&screen, 0);
    // The logo takes the first five columns, then two tabs, then the new-tab button last.
    assert!(bar.starts_with(" ●●● 1:sh 2:sh× "), "the bar reads {bar:?}");
    assert!(
        bar.ends_with('+'),
        "the button sits at the right end: {bar:?}"
    );
    // The active tab is tab 2, so its cells are reversed.
    let theme = theme();
    let active = &screen[0][10];
    assert_eq!(active.ch, '2');
    assert_eq!(active.fg, theme.ui.accent_contrast);
    assert_eq!(active.bg, theme.ui.accent);
    let inactive = &screen[0][5];
    assert_eq!(inactive.ch, '1');
    assert_eq!(inactive.fg, theme.ui.text_muted);
    assert_eq!(inactive.bg, theme.ui.surface);
    // The logo dots carry the three brand tokens, on the bar's surface.
    for (index, dot) in screen[0][1..4].iter().enumerate() {
        assert_eq!(dot.ch, '●');
        assert_eq!(dot.bg, theme.ui.surface);
        assert_eq!(dot.fg, [theme.ui.led1, theme.ui.led2, theme.ui.led3][index]);
    }
}

#[test]
fn a_split_draws_both_panes_and_a_divider_between_them() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let screen = compose(&mux, (41, 10), &theme(), true, |pane| {
        Some(view(&format!("pane-{pane}"), "sh", None))
    });
    let area = pane_area((41, 10), true);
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
        theme().ui.border,
        "the divider takes the border token"
    );
}

#[test]
fn the_cursor_of_the_focused_pane_is_reversed() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let screen = compose(&mux, (41, 10), &theme(), true, |_pane| {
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
    let screen = compose(&mux, (80, 24), &theme(), true, |pane| {
        Some(view(
            &format!("pane {pane}\r\nsecond line of pane {pane}"),
            "sh",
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
fn the_tab_bar_off_switch_gives_the_whole_window_to_the_panes() {
    let mux = Mux::new(0);
    let theme = theme();
    let screen = compose(&mux, (40, 10), &theme, false, |_pane| {
        Some(view("pane text", "sh", None))
    });
    assert_eq!(line(&screen, 0), format!("pane text{}", " ".repeat(31)));
    assert_eq!(pane_area((40, 10), false).y, 0);
    assert_eq!(pane_area((40, 10), false).height, 10);
    // The default stays on, so the bar is still there when the key is true.
    assert_eq!(pane_area((40, 10), true).y, 1);
}

#[test]
fn a_second_theme_changes_the_chrome_colours() {
    let mut mux = Mux::new(0);
    mux.new_tab(1);
    let classic = Theme::builtin("classic-dark").expect("the second built-in theme");
    let screen = compose(&mux, (40, 10), &classic, true, |_pane| {
        Some(view("", "sh", None))
    });
    // Two tabs: the first one is inactive, so it carries the surface and muted text.
    assert_eq!(screen[0][5].bg, classic.ui.surface);
    assert_eq!(screen[0][5].fg, classic.ui.text_muted);
    assert_eq!(screen[0][10].bg, classic.ui.accent);
    assert_ne!(classic.ui.surface, theme().ui.surface);
}

#[test]
fn both_themes_render_to_a_picture() {
    let mut mux = Mux::new(0);
    mux.split(1, Axis::Horizontal).expect("split");
    let mut shots = Vec::new();
    for name in ["trybit-dark", "classic-dark"] {
        let theme = Theme::builtin(name).expect("a built-in theme");
        let screen = compose(&mux, (80, 24), &theme, true, |pane| {
            Some(view(
                &format!("pane {pane}\r\nfor {name}"),
                "sh",
                Some((0, 1)),
            ))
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
