//! The facade over `wezterm-term`.
//!
//! This module is the only place in the program that names an upstream type.
//! It takes our `Geometry` and `Policy`, keeps the `Terminal` private, and hands
//! back strings and numbers. See ADR 0004.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use crate::theme::Theme;
use wezterm_term::color::{ColorAttribute, ColorPalette, RgbColor, SrgbaTuple};
use wezterm_term::input::{KeyCode, KeyModifiers};
use wezterm_term::{Intensity, Terminal, TerminalConfiguration, TerminalSize, Underline};

/// The visible grid, in cells and in pixels.
///
/// `wezterm-term` wants cell counts and the pixel size of the whole grid, so the
/// adapter multiplies. Callers only know cells and one cell size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    pub rows: usize,
    pub cols: usize,
    pub cell_width_px: usize,
    pub cell_height_px: usize,
    pub dpi: u32,
}

impl Geometry {
    /// A geometry for `rows` x `cols` cells with an 8 x 16 px cell and no DPI hint.
    pub fn cells(rows: usize, cols: usize) -> Self {
        Self::with_cell(rows, cols, 8, 16)
    }

    /// A geometry for `rows` x `cols` cells of `cell_width_px` x `cell_height_px`.
    pub fn with_cell(
        rows: usize,
        cols: usize,
        cell_width_px: usize,
        cell_height_px: usize,
    ) -> Self {
        Self {
            rows,
            cols,
            cell_width_px,
            cell_height_px,
            dpi: 0,
        }
    }
}

impl Default for Geometry {
    fn default() -> Self {
        Self::cells(24, 80)
    }
}

/// What the application decides about the emulator, rather than what it learns from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    /// Rows of scrollback kept above the visible area.
    pub scrollback: usize,
}

impl Default for Policy {
    fn default() -> Self {
        // Upstream's own default. It becomes a config key in phase 5.
        Self { scrollback: 3500 }
    }
}

/// The upstream configuration trait. The palette is shared behind a lock so a theme
/// switch reaches upstream's own color queries and its palette fork, and the generation
/// tells upstream that cached config values must be read again.
#[derive(Debug)]
struct AdapterConfig {
    policy: Policy,
    palette: RwLock<ColorPalette>,
    generation: AtomicUsize,
}

impl AdapterConfig {
    fn new(policy: Policy) -> Self {
        Self {
            policy,
            palette: RwLock::new(ColorPalette::default()),
            generation: AtomicUsize::new(0),
        }
    }

    fn set_palette(&self, palette: ColorPalette) {
        match self.palette.write() {
            Ok(mut stored) => *stored = palette,
            Err(poisoned) => *poisoned.into_inner() = palette,
        }
        self.generation.fetch_add(1, Ordering::Release);
    }
}

impl TerminalConfiguration for AdapterConfig {
    fn color_palette(&self) -> ColorPalette {
        match self.palette.read() {
            Ok(palette) => palette.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn generation(&self) -> usize {
        self.generation.load(Ordering::Acquire)
    }

    fn scrollback_size(&self) -> usize {
        self.policy.scrollback
    }
}

/// The program's colour type. The theme and the renderer use it; the adapter converts
/// upstream colours to it at the edge.
pub use crate::colour::Colour;

fn from_srgba(colour: (f32, f32, f32, f32)) -> Colour {
    fn channel(value: f32) -> u8 {
        (value.clamp(0.0, 1.0) * 255.0).round() as u8
    }
    Colour {
        r: channel(colour.0),
        g: channel(colour.1),
        b: channel(colour.2),
    }
}

/// The shape of the terminal cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CursorShape {
    #[default]
    Block,
    Bar,
    Underline,
}

/// A cursor drawn over a cell instead of reversing its colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorMark {
    pub shape: CursorShape,
    pub colour: Colour,
}

/// One cell: the character in it, the colours to draw it with, and its weight and
/// decorations.
///
/// Reverse video is already applied, so a reversed cell has the swapped pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Colour,
    pub bg: Colour,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// A bar or underline cursor drawn over this cell, when one sits here.
    pub cursor: Option<CursorMark>,
}

/// How far along the program says it is, in our own words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Progress {
    /// Nothing to report.
    None,
    /// A share of the work done, 0.0 to 1.0.
    Value(f32),
    /// A share of the work, failed.
    Error(f32),
    /// Busy, with no share to show.
    Busy,
}

/// One key press, in our own words, so no other module names an upstream type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Enter,
    /// Shift with Tab is encoded by upstream as a back tab.
    Tab,
    Backspace,
    Escape,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    /// F1 is 1, F12 is 12.
    Function(u8),
}

impl Key {
    fn upstream(self) -> KeyCode {
        match self {
            Key::Char(ch) => KeyCode::Char(ch),
            Key::Enter => KeyCode::Enter,
            Key::Tab => KeyCode::Tab,
            Key::Backspace => KeyCode::Backspace,
            Key::Escape => KeyCode::Escape,
            Key::Delete => KeyCode::Delete,
            Key::Insert => KeyCode::Insert,
            Key::Home => KeyCode::Home,
            Key::End => KeyCode::End,
            Key::PageUp => KeyCode::PageUp,
            Key::PageDown => KeyCode::PageDown,
            Key::Up => KeyCode::UpArrow,
            Key::Down => KeyCode::DownArrow,
            Key::Left => KeyCode::LeftArrow,
            Key::Right => KeyCode::RightArrow,
            Key::Function(n) => KeyCode::Function(n),
        }
    }
}

/// The modifiers held with a key press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Mods {
    fn upstream(self) -> KeyModifiers {
        let mut mods = KeyModifiers::NONE;
        if self.ctrl {
            mods |= KeyModifiers::CTRL;
        }
        if self.alt {
            mods |= KeyModifiers::ALT;
        }
        if self.shift {
            mods |= KeyModifiers::SHIFT;
        }
        mods
    }
}

/// Upstream's palette, filled from a theme. The 16 ANSI entries and the five scalar
/// colours come from the file; the 216-colour cube and the greys keep upstream's.
fn palette_from(theme: &Theme) -> ColorPalette {
    let mut palette = ColorPalette::default();
    for (index, colour) in theme.ansi.iter().enumerate() {
        palette.colors.0[index] = RgbColor::new_8bpc(colour.r, colour.g, colour.b).into();
    }
    let rgb = |colour: Colour| RgbColor::new_8bpc(colour.r, colour.g, colour.b);
    palette.foreground = rgb(theme.terminal.foreground).into();
    palette.background = rgb(theme.terminal.background).into();
    palette.cursor_bg = rgb(theme.terminal.cursor).into();
    palette.cursor_border = rgb(theme.terminal.cursor).into();
    palette.cursor_fg = rgb(theme.terminal.background).into();
    palette.selection_bg = SrgbaTuple(
        f32::from(theme.terminal.selection.r) / 255.0,
        f32::from(theme.terminal.selection.g) / 255.0,
        f32::from(theme.terminal.selection.b) / 255.0,
        crate::theme::SELECTION_ALPHA,
    );
    palette.selection_fg = SrgbaTuple(0.0, 0.0, 0.0, 0.0);
    palette
}

/// Visits the lines in `start..end` by index from `start`, without cloning them.
///
/// Upstream's `Screen::lines_in_phys_range` clones every `Line`, and
/// `Screen::with_phys_lines` has a slice-index bug when the `VecDeque` wraps, so this
/// adapter borrows each line through `for_each_phys_line` instead.
fn for_lines_in_range(
    screen: &wezterm_term::Screen,
    start: usize,
    end: usize,
    mut f: impl FnMut(usize, &wezterm_term::Line),
) {
    if start >= end {
        return;
    }
    screen.for_each_phys_line(|idx, line| {
        if idx >= start && idx < end {
            f(idx - start, line);
        }
    });
}

/// One terminal: the emulator, fed bytes, read back as text and as cells.
pub struct Emulator {
    term: Terminal,
    config: Arc<AdapterConfig>,
    /// How far above the newest line the view sits, in rows: 0 is the newest line.
    scroll: usize,
}

impl Emulator {
    pub fn new(geometry: Geometry, policy: Policy) -> Self {
        Self::with_writer(geometry, policy, Box::new(std::io::sink()))
    }

    /// Builds an emulator whose encoded input goes to `writer`, which is the pty.
    pub fn with_writer(
        geometry: Geometry,
        policy: Policy,
        writer: Box<dyn std::io::Write + Send>,
    ) -> Self {
        let size = TerminalSize {
            rows: geometry.rows,
            cols: geometry.cols,
            pixel_width: geometry.cols * geometry.cell_width_px,
            pixel_height: geometry.rows * geometry.cell_height_px,
            dpi: geometry.dpi,
        };
        let config = Arc::new(AdapterConfig::new(policy));
        let term = Terminal::new(
            size,
            config.clone(),
            "TryBitTerminal",
            env!("CARGO_PKG_VERSION"),
            writer,
        );
        Self {
            term,
            config,
            scroll: 0,
        }
    }

    /// Encodes one key press and writes it to the pty.
    ///
    /// The encoding is upstream's: it follows the terminal modes the program set,
    /// such as application cursor keys, so we do not write escape sequences here.
    pub fn key_down(&mut self, key: Key, mods: Mods) -> Result<(), String> {
        self.term
            .key_down(key.upstream(), mods.upstream())
            .map_err(|err| format!("cannot encode a key: {err}"))
    }

    /// Resizes the grid. The pty is resized by the caller, which owns it.
    pub fn resize(&mut self, geometry: Geometry) {
        self.term.resize(TerminalSize {
            rows: geometry.rows,
            cols: geometry.cols,
            pixel_width: geometry.cols * geometry.cell_width_px,
            pixel_height: geometry.rows * geometry.cell_height_px,
            dpi: geometry.dpi,
        });
    }

    /// How far along the program says it is: `OSC 9;4`, which a build, a download or a
    /// copy sets. Nothing else guesses at it.
    pub fn progress(&self) -> Progress {
        match self.term.get_progress() {
            wezterm_term::Progress::None => Progress::None,
            wezterm_term::Progress::Percentage(percent) => {
                Progress::Value(f32::from(percent) / 100.0)
            }
            wezterm_term::Progress::Error(percent) => Progress::Error(f32::from(percent) / 100.0),
            wezterm_term::Progress::Indeterminate => Progress::Busy,
        }
    }

    /// Where the cursor is, in cells, or `None` when the program hid it.
    pub fn cursor_cell(&self) -> Option<(usize, usize)> {
        // A view above the newest line does not hold the cursor.
        if self.scroll > 0 {
            return None;
        }
        let cursor = self.term.cursor_pos();
        // The visibility type lives in another upstream crate, so compare against its
        // default, which is `Visible`, rather than naming the type here.
        if cursor.visibility != Default::default() {
            return None;
        }
        Some((cursor.x, cursor.y.max(0) as usize))
    }

    /// The OSC 8 hyperlink on the visible cell at `row` and `col`, when one is there.
    pub fn hyperlink_at(&self, row: usize, col: usize) -> Option<String> {
        let screen = self.term.screen();
        if row >= screen.physical_rows {
            return None;
        }
        let start = screen.phys_row(0).saturating_sub(self.scroll);
        let end = start + screen.physical_rows;
        let mut link = None;
        for_lines_in_range(screen, start, end, |slot, line| {
            if slot == row && link.is_none() {
                if let Some(cell) = line.get_cell(col) {
                    link = cell.attrs().hyperlink().map(|link| link.uri().to_string());
                }
            }
        });
        link
    }

    /// Takes the colours from `theme`: the ANSI 16, the default pair, the cursor and
    /// the selection. The shared config gets the new palette, and upstream reads it
    /// again for color queries and palette forks.
    pub fn set_theme(&mut self, theme: &Theme) {
        self.config.set_palette(palette_from(theme));
        self.term.set_config(self.config.clone());
    }

    /// The default foreground and background, before any attribute applies.
    pub fn default_colours(&self) -> (Colour, Colour) {
        let palette = self.term.palette();
        (
            from_srgba(palette.foreground.into()),
            from_srgba(palette.background.into()),
        )
    }

    /// The physical line number of the top visible row. A selection is kept in these
    /// numbers, so it stays on its text when the view scrolls.
    pub fn visible_first_line(&self) -> usize {
        let screen = self.term.screen();
        screen.phys_row(0).saturating_sub(self.scroll)
    }

    /// The visible rows, one entry per cell, with the character and its two colours.
    ///
    /// The adapter resolves palette indices and true colour here, and swaps the
    /// pair for reverse video, so the renderer never sees an upstream colour type.
    pub fn visible_cells(&self) -> Vec<Vec<Cell>> {
        let mut out = Vec::new();
        self.fill_visible_cells(&mut out);
        out
    }

    /// Fills `out` with the visible rows, reusing the row buffers it already holds.
    /// The palette comes from `Terminal::palette()`, so a program's dynamic color
    /// change and the active theme both show here.
    pub fn fill_visible_cells(&self, out: &mut Vec<Vec<Cell>>) {
        let palette = self.term.palette();
        let mut lut = [Colour { r: 0, g: 0, b: 0 }; 256];
        for (slot, colour) in lut.iter_mut().zip(palette.colors.0.iter()) {
            *slot = from_srgba((*colour).into());
        }
        let default_fg = from_srgba(palette.foreground.into());
        let default_bg = from_srgba(palette.background.into());
        let resolve_fg = |attribute: ColorAttribute| -> Colour {
            match attribute {
                ColorAttribute::Default => default_fg,
                ColorAttribute::PaletteIndex(index) => lut[index as usize],
                other => from_srgba(palette.resolve_fg(other).into()),
            }
        };
        let resolve_bg = |attribute: ColorAttribute| -> Colour {
            match attribute {
                ColorAttribute::Default => default_bg,
                ColorAttribute::PaletteIndex(index) => lut[index as usize],
                other => from_srgba(palette.resolve_bg(other).into()),
            }
        };
        let blank = Cell {
            ch: ' ',
            fg: default_fg,
            bg: default_bg,
            bold: false,
            italic: false,
            underline: false,
            cursor: None,
        };
        let screen = self.term.screen();
        // The view may sit above the newest line: the rows come from the scrollback then.
        let start = screen.phys_row(0).saturating_sub(self.scroll);
        let end = start + screen.physical_rows;
        let cols = screen.physical_cols;
        out.resize_with(screen.physical_rows, Vec::new);
        let mut count = 0usize;
        for_lines_in_range(screen, start, end, |slot, line| {
            let row = &mut out[slot];
            row.clear();
            row.resize(cols, blank);
            for cell in line.visible_cells() {
                let index = cell.cell_index();
                if index >= cols {
                    continue;
                }
                let attrs = cell.attrs();
                let mut fg = resolve_fg(attrs.foreground());
                let mut bg = resolve_bg(attrs.background());
                if attrs.reverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                row[index] = Cell {
                    ch: cell.str().chars().next().unwrap_or(' '),
                    fg,
                    bg,
                    bold: attrs.intensity() == Intensity::Bold,
                    italic: attrs.italic(),
                    underline: attrs.underline() != Underline::None,
                    cursor: None,
                };
            }
            count = count.max(slot + 1);
        });
        out.truncate(count);
    }

    /// The text of one visible row, without allocating the whole screen for it.
    pub fn visible_row_text(&self, row: usize) -> Option<String> {
        let screen = self.term.screen();
        if row >= screen.physical_rows {
            return None;
        }
        let start = screen.phys_row(0).saturating_sub(self.scroll);
        let end = start + screen.physical_rows;
        let mut text = None;
        for_lines_in_range(screen, start, end, |slot, line| {
            if slot == row {
                text = Some(line.as_str().into_owned());
            }
        });
        text
    }

    /// Feed program output. A chunk may end in the middle of an escape sequence.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.term.advance_bytes(bytes);
    }

    /// The text of every line the emulator keeps, oldest first, including the visible
    /// rows. Blank rows at both ends are left out so a saved screen stays small.
    pub fn history_lines(&self) -> Vec<String> {
        let screen = self.term.screen();
        let total = screen.scrollback_rows();
        let mut lines = Vec::new();
        for_lines_in_range(screen, 0, total, |_slot, line| {
            lines.push(line.as_str().trim_end().to_string());
        });
        while lines.last().is_some_and(|line| line.is_empty()) {
            lines.pop();
        }
        let first = lines.iter().position(|line| !line.is_empty()).unwrap_or(0);
        lines.drain(..first);
        lines
    }

    /// Puts saved lines back into a new emulator as if the old program had printed them.
    /// Control characters become spaces, so saved text cannot replay an escape sequence.
    pub fn restore_history(&mut self, lines: &[String]) {
        for line in lines {
            let clean: String = line
                .chars()
                .map(|ch| if ch.is_control() { ' ' } else { ch })
                .collect();
            self.term.advance_bytes(clean.as_bytes());
            self.term.advance_bytes(b"\r\n");
        }
    }

    /// Whether the program asked for a bracketed paste (DECSET 2004). A paste is then
    /// wrapped in the markers, so the program can tell it from typing.
    pub fn bracketed_paste(&self) -> bool {
        self.term.bracketed_paste_enabled()
    }

    /// The visible rows, trailing spaces removed, one string per row.
    ///
    /// `Screen::visible_lines` is `#[cfg(test)]` upstream, so the adapter borrows the
    /// physical range of the visible area through `for_each_phys_line` instead.
    pub fn visible_lines(&self) -> Vec<String> {
        let screen = self.term.screen();
        let start = screen.phys_row(0);
        let end = start + screen.physical_rows;
        let mut lines = Vec::with_capacity(screen.physical_rows);
        for_lines_in_range(screen, start, end, |_slot, line| {
            lines.push(line.as_str().trim_end().to_string());
        });
        lines
    }

    /// Rows that scrolled out of the visible area and are still kept.
    ///
    /// Upstream's `Screen::scrollback_rows` returns the total number of lines,
    /// visible ones included, despite its doc comment. The adapter subtracts the
    /// visible height so the name says what it does.
    pub fn scrollback_rows(&self) -> usize {
        let screen = self.term.screen();
        screen
            .scrollback_rows()
            .saturating_sub(screen.physical_rows)
    }

    /// How far above the newest line the view sits, in rows. Output that arrived while
    /// the view was up can carry it past the oldest line, so it is read against what is
    /// kept.
    pub fn scroll_rows(&self) -> usize {
        self.scroll.min(self.scrollback_rows())
    }

    /// Moves the view by `rows`: positive goes back into the scrollback, negative towards
    /// the newest line. It stops at the newest line and at the oldest line still kept.
    pub fn scroll_by(&mut self, rows: isize) {
        let kept = self.scrollback_rows() as isize;
        self.scroll = (self.scroll as isize + rows).clamp(0, kept) as usize;
    }

    /// Puts the view back on the newest line, as a key press does.
    pub fn scroll_to_bottom(&mut self) {
        self.scroll = 0;
    }
}
