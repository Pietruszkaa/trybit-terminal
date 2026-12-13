//! Turns the tabs and panes into one cell grid for the renderer.
//!
//! This is pure: it takes the layout, the size and one view per pane, and returns
//! the cells the window draws. No window, no pty, so the layout can be tested and
//! rendered to a picture without a display.

use crate::emulator::Cell;
use crate::mux::{Mux, PaneId, Rect};
use crate::theme::Theme;
use crate::ui::title_bar::{Bar, HEIGHT as TAB_BAR_ROWS};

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
    theme: &Theme,
    tab_bar: bool,
    view: impl Fn(PaneId) -> Option<PaneView>,
) -> Vec<Vec<Cell>> {
    let (cols, rows) = grid;
    let blank = Cell {
        ch: ' ',
        fg: theme.terminal.foreground,
        bg: theme.terminal.background,
        bold: false,
        italic: false,
        underline: false,
    };
    let mut screen = vec![vec![blank; cols as usize]; rows as usize];
    if cols == 0 || rows == 0 {
        return screen;
    }
    if tab_bar {
        let bar = Bar::new(mux, cols, theme, |pane| {
            view(pane).map(|pane| pane.title).unwrap_or_default()
        });
        screen[0] = bar.row();
    }

    let area = pane_area(grid, tab_bar);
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
    paint_dividers(&mut screen, &covered, area, theme);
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
pub fn pane_area(grid: (u16, u16), tab_bar: bool) -> Rect {
    let top = if tab_bar { TAB_BAR_ROWS } else { 0 };
    Rect::new(0, top, grid.0, grid.1.saturating_sub(top))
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
            };
        }
    }
}
