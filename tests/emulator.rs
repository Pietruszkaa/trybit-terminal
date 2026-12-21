//! Emulator adapter behavior that needs no pty: the palette contract, borrowed screen
//! traversal, hyperlinks and reusable cell buffers.

use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use trybit_terminal::emulator::{Cell, Colour, Emulator, Geometry, Policy};
use trybit_terminal::theme::Theme;

struct Capture(Arc<Mutex<Vec<u8>>>);

impl Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .expect("capture lock")
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn captured(output: &Arc<Mutex<Vec<u8>>>) -> String {
    String::from_utf8_lossy(&output.lock().expect("capture lock")).into_owned()
}

fn clear_captured(output: &Arc<Mutex<Vec<u8>>>) {
    output.lock().expect("capture lock").clear();
}

/// Upstream sends responses through a writer thread, so wait for the bytes.
fn wait_for_output(output: &Arc<Mutex<Vec<u8>>>, needle: &str) -> String {
    let started = Instant::now();
    loop {
        let text = captured(output);
        if text.contains(needle) {
            return text;
        }
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "waited for {needle:?} in {text:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn x11_rgb(colour: Colour) -> String {
    format!(
        "rgb:{:02x}{:02x}/{:02x}{:02x}/{:02x}{:02x}",
        colour.r, colour.r, colour.g, colour.g, colour.b, colour.b
    )
}

fn emulator_with_capture() -> (Emulator, Arc<Mutex<Vec<u8>>>) {
    let output = Arc::new(Mutex::new(Vec::new()));
    let emulator = Emulator::with_writer(
        Geometry::cells(4, 20),
        Policy::default(),
        Box::new(Capture(Arc::clone(&output))),
    );
    (emulator, output)
}

fn row_text(cells: &[Vec<Cell>], row: usize) -> String {
    cells[row]
        .iter()
        .map(|cell| cell.ch)
        .collect::<String>()
        .trim_end()
        .to_string()
}

#[test]
fn theme_colors_answer_queries_and_dynamic_changes_render() {
    let mut theme = Theme::builtin("dark").expect("the dark theme is built in");
    theme.terminal.background = Colour { r: 1, g: 2, b: 3 };
    theme.ansi[1] = Colour { r: 4, g: 5, b: 6 };
    let (mut emulator, output) = emulator_with_capture();

    emulator.set_theme(&theme);
    assert_eq!(emulator.default_colours().1, theme.terminal.background);

    // OSC 11 asks for the background; the answer comes from the TryBit theme, not from
    // upstream's default palette.
    emulator.feed(b"\x1b]11;?\x07");
    wait_for_output(
        &output,
        &format!("\x1b]11;{}\x1b\\", x11_rgb(theme.terminal.background)),
    );

    // A program's dynamic OSC 11 change shows in blank cells and default colours.
    clear_captured(&output);
    emulator.feed(b"\x1b]11;rgb:10/20/30\x07");
    assert_eq!(
        emulator.default_colours().1,
        Colour {
            r: 0x10,
            g: 0x20,
            b: 0x30
        }
    );
    let cells = emulator.visible_cells();
    assert_eq!(
        cells[0][0].bg,
        Colour {
            r: 0x10,
            g: 0x20,
            b: 0x30
        }
    );

    // OSC 4 set and query change ANSI 1, and SGR 31 resolves to the changed entry.
    clear_captured(&output);
    emulator.feed(b"\x1b]4;1;rgb:12/34/56\x07");
    emulator.feed(b"\x1b]4;1;?\x07");
    wait_for_output(&output, "\x1b]4;1;rgb:1212/3434/5656\x1b\\");
    emulator.feed(b"\x1b[0m\x1b[31mX\x1b[0m");
    let cells = emulator.visible_cells();
    assert_eq!(cells[0][0].ch, 'X');
    assert_eq!(
        cells[0][0].fg,
        Colour {
            r: 0x12,
            g: 0x34,
            b: 0x56
        }
    );

    // OSC 104 resets all colors to the configured theme again.
    clear_captured(&output);
    emulator.feed(b"\x1b]104\x07");
    emulator.feed(b"\x1b]11;?\x07");
    wait_for_output(
        &output,
        &format!("\x1b]11;{}\x1b\\", x11_rgb(theme.terminal.background)),
    );
    let cells = emulator.visible_cells();
    assert_eq!(cells[0][0].fg, theme.ansi[1]);
    assert_eq!(cells[0][0].bg, theme.terminal.background);
}

#[test]
fn hyperlink_reads_the_cell_without_cloning_lines() {
    let mut emulator = Emulator::new(Geometry::cells(4, 30), Policy::default());
    emulator.feed(b"before \x1b]8;;https://example.com\x1b\\link\x1b]8;;\x1b\\ after");
    assert_eq!(
        emulator.visible_row_text(0).as_deref().map(str::trim_end),
        Some("before link after")
    );
    assert_eq!(
        emulator.hyperlink_at(0, 7).as_deref(),
        Some("https://example.com")
    );
    assert_eq!(emulator.hyperlink_at(0, 6), None);
    assert_eq!(emulator.hyperlink_at(0, 20), None);
    assert_eq!(emulator.hyperlink_at(4, 0), None);
}

#[test]
fn wrapped_scrollback_reads_match_the_screen() {
    let mut emulator = Emulator::new(Geometry::cells(4, 20), Policy { scrollback: 24 });
    for index in 0..600 {
        emulator.feed(format!("row {index}\r\n").as_bytes());
    }

    let bottom = emulator.visible_lines();
    assert_eq!(bottom.len(), 4, "one string per visible row");
    let cells = emulator.visible_cells();
    assert_eq!(cells.len(), bottom.len());
    for (row, line) in bottom.iter().enumerate() {
        assert_eq!(cells[row].len(), 20);
        assert_eq!(row_text(&cells, row), *line);
    }
    for (row, line) in bottom.iter().enumerate() {
        assert_eq!(
            emulator.visible_row_text(row).as_deref().map(str::trim_end),
            Some(line.as_str())
        );
    }

    let history = emulator.history_lines();
    let first = history.first().expect("kept history");
    let number: usize = first
        .strip_prefix("row ")
        .and_then(|value| value.parse().ok())
        .expect("history starts with a row");
    assert!(number > 500, "oldest line kept is recent: {first}");
    assert_eq!(history.last().map(String::as_str), Some("row 599"));
    assert!(
        history.len() <= 28,
        "scrollback stays capped: {}",
        history.len()
    );

    emulator.scroll_by(3);
    let scrolled = emulator.visible_cells();
    assert_eq!(scrolled.len(), 4);
    assert_eq!(row_text(&scrolled, 3), bottom[0], "the view moved up");
    for row in 0..4 {
        assert_eq!(
            emulator
                .visible_row_text(row)
                .as_deref()
                .map(str::trim_end)
                .map(str::to_string),
            Some(row_text(&scrolled, row))
        );
    }
    emulator.scroll_to_bottom();
    assert_eq!(emulator.visible_lines(), bottom);
}

#[test]
fn filling_cells_reuses_buffers_and_matches_a_fresh_grid() {
    let mut emulator = Emulator::new(Geometry::cells(3, 8), Policy::default());
    emulator.feed(b"\x1b[31mred\x1b[0m\r\nplain");
    let first = emulator.visible_cells();
    let mut buffer = Vec::new();
    emulator.fill_visible_cells(&mut buffer);
    assert_eq!(buffer, first);
    let capacity: Vec<usize> = buffer.iter().map(Vec::capacity).collect();
    emulator.fill_visible_cells(&mut buffer);
    assert_eq!(buffer, first);
    assert_eq!(
        buffer.iter().map(Vec::capacity).collect::<Vec<_>>(),
        capacity,
        "the row buffers keep their capacity"
    );

    let mut theme = Theme::default();
    theme.terminal.background = Colour { r: 7, g: 8, b: 9 };
    emulator.set_theme(&theme);
    emulator.fill_visible_cells(&mut buffer);
    assert_eq!(buffer, emulator.visible_cells());
    assert_eq!(buffer[0][7].bg, theme.terminal.background);

    // A smaller grid filled into the old buffer leaves no stale rows or columns.
    let mut large = Emulator::new(Geometry::cells(4, 10), Policy::default());
    large.feed(b"AAAA\r\nBBBB\r\nCCCC\r\nDDDD");
    large.fill_visible_cells(&mut buffer);
    assert_eq!(buffer.len(), 4);
    let mut small = Emulator::new(Geometry::cells(2, 5), Policy::default());
    small.feed(b"xx");
    small.fill_visible_cells(&mut buffer);
    assert_eq!(buffer.len(), 2);
    assert!(buffer.iter().all(|row| row.len() == 5));
    assert_eq!(row_text(&buffer, 0), "xx");
}
