//! The facade over `wezterm-term`.
//!
//! This module is the only place in the program that names an upstream type.
//! It takes our `Geometry` and `Policy`, keeps the `Terminal` private, and hands
//! back strings and numbers. See ADR 0004.

use std::sync::Arc;

use wezterm_term::color::ColorPalette;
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
        Self {
            rows,
            cols,
            cell_width_px: 8,
            cell_height_px: 16,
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

/// The upstream configuration trait, satisfied with the defaults we chose in ADR 0004.
#[derive(Debug)]
struct AdapterConfig {
    policy: Policy,
}

impl TerminalConfiguration for AdapterConfig {
    fn color_palette(&self) -> ColorPalette {
        ColorPalette::default()
    }

    fn scrollback_size(&self) -> usize {
        self.policy.scrollback
    }
}

/// One colour, 8 bits per channel, sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Colour {
    /// The colour as a clear value: 0.0 to 1.0 per channel, opaque.
    pub fn rgba_f64(self) -> [f64; 4] {
        [
            self.r as f64 / 255.0,
            self.g as f64 / 255.0,
            self.b as f64 / 255.0,
            1.0,
        ]
    }

    /// The colour as the renderer wants it: 0.0 to 1.0 per channel, opaque.
    pub fn rgba(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            1.0,
        ]
    }

    fn from_srgba(colour: (f32, f32, f32, f32)) -> Self {
        fn channel(value: f32) -> u8 {
            (value.clamp(0.0, 1.0) * 255.0).round() as u8
        }
        Self {
            r: channel(colour.0),
            g: channel(colour.1),
            b: channel(colour.2),
        }
    }
}

/// One cell: the character in it, the colours to draw it with, and its weight and
/// decorations.
///
/// Reverse video is already applied, so a reversed cell has the swapped pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: Colour,
    pub bg: Colour,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

/// One terminal: the emulator, fed bytes, read back as text and as cells.
pub struct Emulator {
    term: Terminal,
    palette: ColorPalette,
}

impl Emulator {
    pub fn new(geometry: Geometry, policy: Policy) -> Self {
        let size = TerminalSize {
            rows: geometry.rows,
            cols: geometry.cols,
            pixel_width: geometry.cols * geometry.cell_width_px,
            pixel_height: geometry.rows * geometry.cell_height_px,
            dpi: geometry.dpi,
        };
        let config = AdapterConfig { policy };
        let palette = config.color_palette();
        let term = Terminal::new(
            size,
            Arc::new(config),
            "TryBitTerminal",
            env!("CARGO_PKG_VERSION"),
            // Phase 2 has no pty. Answerback and encoded input go nowhere.
            Box::new(std::io::sink()),
        );
        Self { term, palette }
    }

    /// The default foreground and background, before any attribute applies.
    pub fn default_colours(&self) -> (Colour, Colour) {
        (
            Colour::from_srgba(self.palette.foreground.into()),
            Colour::from_srgba(self.palette.background.into()),
        )
    }

    /// The visible rows, one entry per cell, with the character and its two colours.
    ///
    /// The adapter resolves palette indices and true colour here, and swaps the
    /// pair for reverse video, so the renderer never sees an upstream colour type.
    pub fn visible_cells(&self) -> Vec<Vec<Cell>> {
        let (default_fg, default_bg) = self.default_colours();
        let blank = Cell {
            ch: ' ',
            fg: default_fg,
            bg: default_bg,
            bold: false,
            italic: false,
            underline: false,
        };
        let screen = self.term.screen();
        let start = screen.phys_row(0);
        let end = start + screen.physical_rows;
        let cols = screen.physical_cols;
        screen
            .lines_in_phys_range(start..end)
            .iter()
            .map(|line| {
                let mut row = vec![blank.clone(); cols];
                for cell in line.visible_cells() {
                    let index = cell.cell_index();
                    if index >= cols {
                        continue;
                    }
                    let attrs = cell.attrs();
                    let mut fg =
                        Colour::from_srgba(self.palette.resolve_fg(attrs.foreground()).into());
                    let mut bg =
                        Colour::from_srgba(self.palette.resolve_bg(attrs.background()).into());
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
                    };
                }
                row
            })
            .collect()
    }

    /// Feed program output. A chunk may end in the middle of an escape sequence.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.term.advance_bytes(bytes);
    }

    /// The visible rows, trailing spaces removed, one string per row.
    ///
    /// `Screen::visible_lines` is `#[cfg(test)]` upstream, so the adapter reads
    /// the physical range of the visible area instead: the screen exposes
    /// `physical_rows`, `phys_row` and `lines_in_phys_range`.
    pub fn visible_lines(&self) -> Vec<String> {
        let screen = self.term.screen();
        let start = screen.phys_row(0);
        let end = start + screen.physical_rows;
        screen
            .lines_in_phys_range(start..end)
            .iter()
            .map(|line| line.as_str().trim_end().to_string())
            .collect()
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
}
