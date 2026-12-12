//! Golden-image check: the same grid, rendered offscreen, must match a stored PNG.
//!
//! A font change, an atlas change or a pipeline change moves pixels, and this test
//! fails. Look at the picture you get, then accept it on purpose with
//! `TRYBIT_UPDATE_GOLDEN=1 cargo test --test golden`.
//!
//! The stored image is a picture of this machine's font and this machine's driver.
//! On another machine, regenerate it and commit the result.

use std::fs;
use std::path::Path;

use trybit_terminal::emulator::{Emulator, Geometry, Policy};
use trybit_terminal::render::offscreen::{read_png, write_png, Offscreen};

const FIXTURES: [&str; 3] = [
    "tests/fixtures/01-plain-text.vt",
    "tests/fixtures/02-sgr-colour.vt",
    "tests/fixtures/07-attributes.vt",
];

fn emulator() -> Emulator {
    let mut emulator = Emulator::new(Geometry::default(), Policy::default());
    for path in FIXTURES {
        let bytes = fs::read(path).expect("fixture must exist");
        emulator.feed(&bytes);
    }
    emulator
}

#[test]
fn grid_matches_the_stored_image() {
    let emulator = emulator();
    let background = emulator.default_colours().1;
    let mut offscreen = Offscreen::new_grid(80, 24, background).expect("offscreen renderer");
    let (width, height) = offscreen.size();
    let pixels = render_all(&mut offscreen, &emulator.visible_cells());
    assert_eq!(
        pixels.len(),
        (width * height * 4) as usize,
        "the readback is not a full frame"
    );

    let golden = Path::new("tests/golden/grid-80x24.png");
    if std::env::var("TRYBIT_UPDATE_GOLDEN").as_deref() == Ok("1") {
        write_png(golden, width, height, &pixels).expect("write the golden image");
        eprintln!(
            "golden updated: {}x{}, font {}, {} quads",
            width,
            height,
            offscreen.font_name(),
            offscreen.quads()
        );
        return;
    }

    let (golden_width, golden_height, stored) = read_png(golden).expect("read the golden image");
    assert_eq!(
        (golden_width, golden_height),
        (width, height),
        "the stored image has another size; regenerate it"
    );

    let tolerance: usize = std::env::var("TRYBIT_GOLDEN_MAX_DIFF_PIXELS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut different = 0;
    let actual_pixels = pixels.as_chunks::<4>().0;
    let expected_pixels = stored.as_chunks::<4>().0;
    for (actual, expected) in actual_pixels.iter().zip(expected_pixels) {
        if actual != expected {
            different += 1;
        }
    }

    if different > tolerance {
        let actual = Path::new("target/golden-actual/grid-80x24.png");
        let _ = write_png(actual, width, height, &pixels);
        panic!(
            "{different} of {} pixels differ from the stored image (tolerance {tolerance}).\n\
             The frame that was drawn is in {}.\n\
             If that picture is correct, accept it with: TRYBIT_UPDATE_GOLDEN=1 cargo test --test golden",
            width * height,
            actual.display()
        );
    }
}

/// Renders until the atlas has rasterised every character on the screen. New text is
/// drawn over several frames, so one frame is not the whole picture.
fn render_all(
    offscreen: &mut Offscreen,
    screen: &[Vec<trybit_terminal::emulator::Cell>],
) -> Vec<u8> {
    loop {
        let pixels = offscreen.render(screen).expect("render a frame");
        if !offscreen.pending() {
            return pixels;
        }
    }
}
