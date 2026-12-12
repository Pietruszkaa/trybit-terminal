//! Turns the tabs and panes into one cell grid for the renderer.
//!
//! This is pure: it takes the layout, the size and one view per pane, and returns
//! the cells the window draws. No window, no pty, so the layout can be tested and
//! rendered to a picture without a display.

use crate::emulator::{Cell, Colour};
use crate::mux::{Mux, PaneId, Rect};

/// The rows the tab bar takes at the top of the window.
pub const TAB_BAR_ROWS: u16 = 1;

/// What one pane shows: its cells, where its cursor is, and its title.
pub struct PaneView {
    pub cells: Vec<Vec<Cell>>,
    pub cursor: Option<(usize, usize)>,
    pub title: String,
}

/// Builds the grid: the tab bar on top, then every pane of the active tab, with a
/// divider cell between panes and the cursor of the focused pane reversed.
pub fn compose(
    mux: &Mux,
    grid: (u16, u16),
    colours: (Colour, Colour),
    view: impl Fn(PaneId) -> Option<PaneView>,
) -> Vec<Vec<Cell>> {
    let (foreground, background) = colours;
    let (cols, rows) = grid;
    let blank = Cell {
        ch: ' ',
        fg: foreground,
        bg: background,
        bold: false,
        italic: false,
        underline: false,
    };
    let mut screen = vec![vec![blank; cols as usize]; rows as usize];
    if cols == 0 || rows == 0 {
        return screen;
    }
    paint_tab_bar(&mut screen, mux, colours, &view);

    let area = pane_area(grid);
    let rects = mux.active_tab().rects(area);
    let mut covered = vec![vec![false; cols as usize]; rows as usize];
    let mut focused_cursor = None;
    for (pane, rect) in &rects {
        let Some(pane_view) = view(*pane) else {
            continue;
        };
        if *pane == mux.focused() {
            focused_cursor = pane_view.cursor;
        }
        for row in 0..rect.height as usize {
            for col in 0..rect.width as usize {
                let (x, y) = (rect.x as usize + col, rect.y as usize + row);
                if y >= rows as usize || x >= cols as usize {
                    continue;
                }
                covered[y][x] = true;
                if let Some(cell) = pane_view.cells.get(row).and_then(|line| line.get(col)) {
                    screen[y][x] = cell.clone();
                }
            }
        }
    }
    paint_dividers(&mut screen, &covered, area, colours);
    if let Some((x, y)) = focused_cursor {
        if let Some((_, rect)) = rects.iter().find(|(pane, _)| *pane == mux.focused()) {
            if x < rect.width as usize && y < rect.height as usize {
                let cell = &mut screen[rect.y as usize + y][rect.x as usize + x];
                std::mem::swap(&mut cell.fg, &mut cell.bg);
            }
        }
    }
    screen
}

/// The cells the panes may use: everything below the tab bar.
pub fn pane_area(grid: (u16, u16)) -> Rect {
    Rect::new(0, TAB_BAR_ROWS, grid.0, grid.1.saturating_sub(TAB_BAR_ROWS))
}

fn paint_tab_bar(
    screen: &mut [Vec<Cell>],
    mux: &Mux,
    colours: (Colour, Colour),
    view: &impl Fn(PaneId) -> Option<PaneView>,
) {
    let (foreground, background) = colours;
    let mut x = 0usize;
    for (index, tab) in mux.tabs().iter().enumerate() {
        let title = view(tab.focus)
            .map(|pane| pane.title)
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| "shell".to_string());
        let label = format!(" {}:{} ", index + 1, title);
        let active = index == mux.active();
        for ch in label.chars() {
            if x >= screen[0].len() {
                return;
            }
            let (fg, bg) = if active {
                (background, foreground)
            } else {
                (foreground, background)
            };
            screen[0][x] = Cell {
                ch,
                fg,
                bg,
                bold: active,
                italic: false,
                underline: false,
            };
            x += 1;
        }
    }
}

/// Paints the cells between panes, so a split is visible.
fn paint_dividers(
    screen: &mut [Vec<Cell>],
    covered: &[Vec<bool>],
    area: Rect,
    colours: (Colour, Colour),
) {
    let divider = mix(colours.0, colours.1);
    for row in area.y as usize..(area.y + area.height) as usize {
        for col in area.x as usize..(area.x + area.width) as usize {
            if covered[row][col] {
                continue;
            }
            screen[row][col] = Cell {
                ch: ' ',
                fg: divider,
                bg: divider,
                bold: false,
                italic: false,
                underline: false,
            };
        }
    }
}

/// The colour halfway between two colours, for dividers.
fn mix(a: Colour, b: Colour) -> Colour {
    let half = |x: u8, y: u8| ((u16::from(x) + u16::from(y)) / 2) as u8;
    Colour {
        r: half(a.r, b.r),
        g: half(a.g, b.g),
        b: half(a.b, b.b),
    }
}
