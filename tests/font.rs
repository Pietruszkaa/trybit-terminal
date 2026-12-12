//! A font change applies to a live renderer: the atlas is rasterised again in place,
//! the cell size follows it, and the next frame draws with the new font.

use trybit_terminal::emulator::{Cell, Emulator, Geometry, Policy};
use trybit_terminal::render::offscreen::Offscreen;
use trybit_terminal::theme::Theme;

fn screen(text: &str) -> Vec<Vec<Cell>> {
    let mut emulator = Emulator::new(Geometry::cells(10, 40), Policy::default());
    emulator.feed(text.as_bytes());
    emulator.visible_cells()
}

fn background() -> trybit_terminal::emulator::Colour {
    Theme::default().ui.bg
}

#[test]
fn a_bigger_font_rebuilds_the_atlas_and_the_grid() {
    let mut offscreen = Offscreen::new_grid(40, 10, background()).expect("offscreen renderer");
    let before = offscreen.cell_size();

    offscreen
        .render(&screen("before the change"))
        .expect("a frame with the old font");

    let after = offscreen
        .set_font(24.0, "")
        .expect("the atlas is rasterised again in place");

    assert!(
        after.1 > before.1,
        "a 24 px font is taller than the 15 px one: {after:?} against {before:?}"
    );
    assert_eq!(offscreen.cell_size(), after);
    assert_eq!(
        offscreen.size(),
        (40 * after.0, 10 * after.1),
        "the target is rebuilt for the new cell size"
    );

    let frame = offscreen
        .render(&screen("after the change"))
        .expect("a frame with the new font");
    assert!(!frame.is_empty(), "the new atlas draws a frame");
}

#[test]
fn a_font_the_system_does_not_have_falls_back_like_at_start() {
    let mut offscreen = Offscreen::new_grid(40, 10, background()).expect("offscreen renderer");
    let default = offscreen.cell_size();

    let after = offscreen
        .set_font(15.0, "No Such Font For TryBit 12345")
        .expect("an unknown family falls back to the monospace face");
    assert_eq!(after, default, "the fallback has the monospace metrics");

    offscreen
        .render(&screen("still draws"))
        .expect("the fallback font draws a frame");
}

/// The config's font size is logical: the atlas gets physical pixels, so text keeps its
/// apparent size when a display reports a scale other than 1.
#[test]
fn the_font_size_follows_the_window_scale() {
    use trybit_terminal::app::font_pixels;
    assert_eq!(font_pixels(15.0, 1.0), 15.0);
    assert_eq!(font_pixels(15.0, 2.0), 30.0);
    assert_eq!(font_pixels(15.0, 1.5), 22.5);
}
