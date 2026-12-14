//! Where the shell sits in the window, in whole pixels.
//!
//! The bar is a band of pixels at the top; the terminal owns everything below it. These
//! two sums are here, away from the window, so the off switch and the row count can be
//! checked without a display.

use super::status_bar;
use super::title_bar;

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

/// The cell grid a window of `size` holds between a band of `top` pixels and one of
/// `bottom`, with `margin` pixels of empty border on every side. A window too short for
/// one row still gets one row, so the panes are never asked for zero.
pub fn grid_for(
    size: (u32, u32),
    cell: (u32, u32),
    top: u32,
    bottom: u32,
    margin: u32,
) -> (u16, u16) {
    if cell.0 == 0 || cell.1 == 0 {
        return (1, 1);
    }
    let width = size.0.saturating_sub(2 * margin);
    let rows = size
        .1
        .saturating_sub(top)
        .saturating_sub(bottom)
        .saturating_sub(2 * margin)
        / cell.1;
    ((width / cell.0).max(1) as u16, rows.max(1) as u16)
}
