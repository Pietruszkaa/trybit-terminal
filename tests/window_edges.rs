//! The window's edges: which strip a pointer is on, and the direction the desktop resizes
//! in. The window has no frame, so this arithmetic is the frame's.

use trybit_terminal::app::chrome::{edge_at, Edge};
use winit::window::ResizeDirection;

const SIZE: (u32, u32) = (800, 600);

#[test]
fn inside_the_window_is_no_edge() {
    assert_eq!(edge_at((400.0, 300.0), SIZE, 1.0), None);
    assert_eq!(edge_at((100.0, 100.0), SIZE, 1.0), None);
    // Outside the window, which a pointer crossing an edge can be.
    assert_eq!(edge_at((-1.0, 300.0), SIZE, 1.0), None);
    assert_eq!(edge_at((900.0, 300.0), SIZE, 1.0), None);
}

#[test]
fn each_edge_and_corner_has_its_own_strip() {
    assert_eq!(edge_at((2.0, 300.0), SIZE, 1.0), Some(Edge::Left));
    assert_eq!(edge_at((798.0, 300.0), SIZE, 1.0), Some(Edge::Right));
    assert_eq!(edge_at((400.0, 2.0), SIZE, 1.0), Some(Edge::Top));
    assert_eq!(edge_at((400.0, 598.0), SIZE, 1.0), Some(Edge::Bottom));
    assert_eq!(edge_at((2.0, 2.0), SIZE, 1.0), Some(Edge::TopLeft));
    assert_eq!(edge_at((798.0, 2.0), SIZE, 1.0), Some(Edge::TopRight));
    assert_eq!(edge_at((2.0, 598.0), SIZE, 1.0), Some(Edge::BottomLeft));
    assert_eq!(edge_at((798.0, 598.0), SIZE, 1.0), Some(Edge::BottomRight));
    // Five points in is still the strip, seven is not.
    assert_eq!(edge_at((5.0, 300.0), SIZE, 1.0), Some(Edge::Left));
    assert_eq!(edge_at((7.0, 300.0), SIZE, 1.0), None);
}

#[test]
fn a_dense_display_gets_a_strip_of_the_same_apparent_width() {
    // At scale 2 the strip is twice as many pixels, so it looks the same size.
    assert_eq!(edge_at((9.0, 300.0), SIZE, 2.0), Some(Edge::Left));
    assert_eq!(edge_at((13.0, 300.0), SIZE, 2.0), None);
}

#[test]
fn the_direction_holds_the_opposite_corner_still() {
    assert_eq!(Edge::Left.direction(), ResizeDirection::West);
    assert_eq!(Edge::TopRight.direction(), ResizeDirection::NorthEast);
    assert_eq!(
        Edge::BottomRight.direction(),
        ResizeDirection::SouthEast,
        "the grip in the corner resizes as it always did"
    );
}

#[test]
fn a_window_smaller_than_two_strips_is_all_corner() {
    // Both edges are within the strip: the corner wins, so the press still resizes.
    assert_eq!(edge_at((2.0, 2.0), (8, 8), 1.0), Some(Edge::TopLeft));
    assert_eq!(edge_at((6.0, 6.0), (8, 8), 1.0), Some(Edge::BottomRight));
}

#[test]
fn the_bars_buttons_keep_their_corner() {
    use trybit_terminal::app::chrome::over_controls;
    // The three buttons take the last 102 points of the bar's top band.
    assert!(over_controls((700.0, 2.0), SIZE, 1.0), "the close button");
    assert!(over_controls((798.0, 19.0), SIZE, 1.0));
    assert!(!over_controls((690.0, 2.0), SIZE, 1.0), "left of them");
    assert!(!over_controls((798.0, 200.0), SIZE, 1.0), "below the bar");
    // The same room in pixels on a dense display.
    assert!(over_controls((1400.0, 4.0), (1600, 1200), 2.0));
    assert!(!over_controls((1380.0, 4.0), (1600, 1200), 2.0));
}
