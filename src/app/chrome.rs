//! The window's edges and corners: the strips that resize it.
//!
//! The window has no desktop frame (`with_decorations(false)`), and a frame is what
//! normally offers the edges to the pointer. So the program works out which edge the
//! pointer is on, sets the matching cursor, and on a press asks the desktop to resize
//! from that edge. The arithmetic is pure, so the strips can be checked without a window.

use crate::ui::title_bar;
use winit::window::CursorIcon;
use winit::window::ResizeDirection;

/// How thick the strip at an edge is, in points.
pub const BORDER: f64 = 6.0;

/// The bar draws three buttons in its top right. Their room is the buttons', not the
/// edge's: a strip over the close button would resize the window when the person meant to
/// close it.
const BUTTONS: f64 = 3.0;

/// Whether a pointer is over the bar's buttons, in a window of `size` pixels.
pub fn over_controls(pos: (f64, f64), size: (u32, u32), scale: f64) -> bool {
    let x = pos.0 / scale;
    let y = pos.1 / scale;
    let right = f64::from(size.0) / scale;
    let room = BUTTONS * f64::from(title_bar::CONTROL);
    y < f64::from(title_bar::HEIGHT) && x >= right - room
}

/// The edge a pointer is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Edge {
    /// The direction the desktop resizes in, which is also the corner it holds still.
    pub fn direction(self) -> ResizeDirection {
        match self {
            Edge::Left => ResizeDirection::West,
            Edge::Right => ResizeDirection::East,
            Edge::Top => ResizeDirection::North,
            Edge::Bottom => ResizeDirection::South,
            Edge::TopLeft => ResizeDirection::NorthWest,
            Edge::TopRight => ResizeDirection::NorthEast,
            Edge::BottomLeft => ResizeDirection::SouthWest,
            Edge::BottomRight => ResizeDirection::SouthEast,
        }
    }

    /// The cursor that says which way this edge resizes. The window system already knows
    /// the pair of directions and its own arrows, so it is asked rather than repeated.
    pub fn cursor(self) -> CursorIcon {
        CursorIcon::from(self.direction())
    }
}

/// Which edge a pointer at `pos` is on, in a window of `size` pixels. `scale` turns the
/// strip's points into pixels, so the strip is as easy to hit on a dense display.
/// `None` is a pointer inside the window, away from every edge.
pub fn edge_at(pos: (f64, f64), size: (u32, u32), scale: f64) -> Option<Edge> {
    let (x, y) = pos;
    let (width, height) = (f64::from(size.0), f64::from(size.1));
    if x < 0.0 || y < 0.0 || x > width || y > height {
        return None;
    }
    let border = BORDER * scale;
    // A window narrower than two strips is all edge: the corners keep the answer.
    let on_left = x < border;
    let on_right = x > width - border;
    let on_top = y < border;
    let on_bottom = y > height - border;
    match (on_top, on_bottom, on_left, on_right) {
        (true, _, true, _) => Some(Edge::TopLeft),
        (true, _, _, true) => Some(Edge::TopRight),
        (_, true, true, _) => Some(Edge::BottomLeft),
        (_, true, _, true) => Some(Edge::BottomRight),
        (true, _, _, _) => Some(Edge::Top),
        (_, true, _, _) => Some(Edge::Bottom),
        (_, _, true, _) => Some(Edge::Left),
        (_, _, _, true) => Some(Edge::Right),
        _ => None,
    }
}
