//! Turns the tabs and panes into one cell grid for the renderer.
//!
//! This is pure: it takes the layout, the size and one view per pane, and returns
//! the cells the window draws. No window, no pty, so the layout can be tested and
//! rendered to a picture without a display. The grid is only the terminal: the title
//! bar is drawn with egui, below which this grid is placed (ADR 0008).

use crate::emulator::{Cell, CursorMark, CursorShape};
use crate::mux::{Mux, PaneId, Rect};
use crate::theme::Theme;

/// What one pane shows: its cells, and where its cursor is.
pub struct PaneView {
    pub cells: Vec<Vec<Cell>>,
    pub cursor: Option<(usize, usize)>,
}

/// Builds the grid: every pane of the active tab, with a divider cell between panes and
/// the cursor of the focused pane reversed.
pub fn compose(
    mux: &Mux,
    grid: (u16, u16),
    theme: &Theme,
    view: impl Fn(PaneId) -> Option<PaneView>,
) -> Vec<Vec<Cell>> {
    compose_with_cursor(mux, grid, theme, CursorShape::Block, view)
}

/// Builds the grid with the cursor drawn in `shape`. A block cursor reverses the cell;
/// a bar or underline marks it for the painter to draw over it.
pub fn compose_with_cursor(
    mux: &Mux,
    grid: (u16, u16),
    theme: &Theme,
    shape: CursorShape,
    view: impl Fn(PaneId) -> Option<PaneView>,
) -> Vec<Vec<Cell>> {
    let mark = |cell: &mut Cell| match shape {
        CursorShape::Block => std::mem::swap(&mut cell.fg, &mut cell.bg),
        shape => {
            cell.cursor = Some(CursorMark {
                shape,
                colour: theme.terminal.cursor,
            });
        }
    };
    let (cols, rows) = grid;
    let area = pane_area(grid);
    let rects = mux.active_tab().rects(area);
    // One pane filling the grid needs no blank copy, no coverage map and no divider
    // pass: its rows are already the screen, with only the cursor to reverse.
    if cols > 0 && rows > 0 {
        if let [(pane, rect)] = rects.as_slice() {
            if rect.x == area.x
                && rect.y == area.y
                && rect.width == area.width
                && rect.height == area.height
            {
                if let Some(mut view) = view(*pane) {
                    if view.cells.len() == rect.height as usize
                        && view
                            .cells
                            .iter()
                            .all(|line| line.len() == rect.width as usize)
                    {
                        if *pane == mux.focused() {
                            if let Some((x, y)) = view.cursor {
                                if x < rect.width as usize && y < rect.height as usize {
                                    mark(&mut view.cells[y][x]);
                                }
                            }
                        }
                        return view.cells;
                    }
                }
            }
        }
    }
    let blank = Cell {
        ch: ' ',
        fg: theme.terminal.foreground,
        bg: theme.terminal.background,
        bold: false,
        italic: false,
        underline: false,
        cursor: None,
    };
    let mut screen = vec![vec![blank; cols as usize]; rows as usize];
    if cols == 0 || rows == 0 {
        return screen;
    }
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
                    screen[y][x] = *cell;
                }
            }
        }
    }
    paint_dividers(&mut screen, &covered, area, theme);
    if let Some((x, y)) = focused_cursor {
        if let Some((_, rect)) = rects.iter().find(|(pane, _)| *pane == mux.focused()) {
            if x < rect.width as usize && y < rect.height as usize {
                let cell = &mut screen[rect.y as usize + y][rect.x as usize + x];
                mark(cell);
            }
        }
    }
    screen
}

/// The cells the panes may use: the whole grid.
pub fn pane_area(grid: (u16, u16)) -> Rect {
    Rect::new(0, 0, grid.0, grid.1)
}

/// Paints the cells between panes, so a split is visible.
fn paint_dividers(screen: &mut [Vec<Cell>], covered: &[Vec<bool>], area: Rect, theme: &Theme) {
    let divider = theme.ui.border;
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
                cursor: None,
            };
        }
    }
}
