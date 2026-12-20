//! Where the shell sits in the window, in whole pixels.
//!
//! The bar is a band of pixels at the top and the status bar one at the bottom; the
//! right sidebar is a column of its own. The terminal owns what is left. These sums are
//! here, away from the window, so the off switches and the row count can be checked
//! without a display.

use crate::config::SidebarSide;

use super::status_bar;
use super::title_bar;

/// The sidebar's footprint in physical pixels: the rail's width, or none when it is
/// hidden. The names that float out of the rail take no room of their own.
pub fn sidebar_width(scale: f64, points: f32) -> u32 {
    (f64::from(points) * scale).round() as u32
}

/// How far the grid moves right when the rail is shown on the left. A right rail or a
/// hidden one moves the grid by nothing.
pub fn sidebar_offset(scale: f64, points: f32, side: SidebarSide) -> u32 {
    match side {
        SidebarSide::Left => sidebar_width(scale, points),
        SidebarSide::Right => 0,
    }
}

/// The title bar's height in physical pixels: 0 when the bar is switched off, so the
/// terminal gets the whole window.
pub fn bar_height(scale: f64, on: bool) -> u32 {
    if !on {
        return 0;
    }
    (f64::from(title_bar::HEIGHT) * scale).round() as u32
}

/// The status bar's height in physical pixels, 0 when it is switched off.
pub fn status_height(scale: f64, on: bool) -> u32 {
    if !on {
        return 0;
    }
    (f64::from(status_bar::HEIGHT) * scale).round() as u32
}

/// One pane's rectangle in logical points: its cells, the grid's top left corner and the
/// cell size, all in physical pixels, divided by the window's scale. The window marks the
/// focused pane with it, so the focus is visible even when the program hides the cursor.
pub fn pane_points(
    rect: crate::mux::Rect,
    origin: (u32, u32),
    cell: (u32, u32),
    scale: f64,
) -> (f32, f32, f32, f32) {
    let x = (f64::from(origin.0) + f64::from(rect.x) * f64::from(cell.0)) / scale;
    let y = (f64::from(origin.1) + f64::from(rect.y) * f64::from(cell.1)) / scale;
    let width = f64::from(rect.width) * f64::from(cell.0) / scale;
    let height = f64::from(rect.height) * f64::from(cell.1) / scale;
    (x as f32, y as f32, width as f32, height as f32)
}

/// The pane whose cell rectangle holds the point `(x, y)` in physical pixels: `origin` is
/// the grid's top left corner and `cell` one cell's size, also in physical pixels. The
/// divider between two panes belongs to neither, and so does anything outside them.
pub fn pane_at(
    rects: &[(crate::mux::PaneId, crate::mux::Rect)],
    origin: (u32, u32),
    cell: (u32, u32),
    x: f64,
    y: f64,
) -> Option<crate::mux::PaneId> {
    if cell.0 == 0 || cell.1 == 0 {
        return None;
    }
    let (cw, ch) = (f64::from(cell.0), f64::from(cell.1));
    rects.iter().find_map(|(pane, rect)| {
        let left = f64::from(origin.0) + f64::from(rect.x) * cw;
        let top = f64::from(origin.1) + f64::from(rect.y) * ch;
        let right = left + f64::from(rect.width) * cw;
        let bottom = top + f64::from(rect.height) * ch;
        (x >= left && x < right && y >= top && y < bottom).then_some(*pane)
    })
}

/// The cell grid a window of `size` holds between a band of `top` pixels and one of
/// `bottom`, beside a sidebar of `right` pixels, with `margin` pixels of empty border on
/// every side. A window too short for one row still gets one row, so the panes are never
/// asked for zero.
#[allow(clippy::too_many_arguments)]
pub fn grid_for(
    size: (u32, u32),
    cell: (u32, u32),
    top: u32,
    bottom: u32,
    right: u32,
    margin: u32,
) -> (u16, u16) {
    if cell.0 == 0 || cell.1 == 0 {
        return (1, 1);
    }
    let width = size.0.saturating_sub(right).saturating_sub(2 * margin);
    let rows = size
        .1
        .saturating_sub(top)
        .saturating_sub(bottom)
        .saturating_sub(2 * margin)
        / cell.1;
    ((width / cell.0).max(1) as u16, rows.max(1) as u16)
}
