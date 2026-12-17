//! A colour in a theme file reaches the picture as that colour.
//!
//! The renderer writes linear values into an sRGB target, so a colour that is passed
//! through unconverted comes out lighter than the file says. This test fails when that
//! happens: it draws one cell of a known colour and reads the pixel back.

use trybit_terminal::colour::Colour;
use trybit_terminal::emulator::Cell;
use trybit_terminal::render::offscreen::Offscreen;

fn cell(ch: char, fg: Colour, bg: Colour) -> Cell {
    Cell {
        ch,
        fg,
        bg,
        bold: false,
        italic: false,
        underline: false,
        cursor: None,
    }
}

fn render(screen: &[Vec<Cell>], background: Colour) -> (u32, Vec<u8>) {
    let mut offscreen =
        Offscreen::new_grid(screen[0].len() as u32, screen.len() as u32, background)
            .expect("an offscreen renderer");
    let (width, _height) = offscreen.size();
    loop {
        let pixels = offscreen.render(screen).expect("the frame must render");
        if !offscreen.pending() {
            return (width, pixels);
        }
    }
}

#[test]
fn a_background_colour_reaches_the_picture_as_it_is_written() {
    let black = Colour::from_hex("test.background", "#000000").expect("black");
    let surface = Colour::from_hex("test.surface", "#1b1f26").expect("surface");
    let screen = vec![vec![cell(' ', surface, surface); 4]; 2];
    let (_width, pixels) = render(&screen, black);
    // The first pixel is inside the first cell's background.
    let at = 0;
    assert_eq!(
        (pixels[at], pixels[at + 1], pixels[at + 2]),
        (surface.r, surface.g, surface.b),
        "the theme says {}, the picture shows #{:02x}{:02x}{:02x}",
        surface.to_hex(),
        pixels[at],
        pixels[at + 1],
        pixels[at + 2]
    );
}

#[test]
fn a_clear_colour_reaches_the_picture_as_it_is_written() {
    let bg = Colour::from_hex("test.background", "#14171c").expect("a background");
    let screen = vec![vec![cell(' ', bg, bg); 2]; 2];
    let (_, pixels) = render(&screen, bg);
    assert_eq!(
        (pixels[0], pixels[1], pixels[2]),
        (bg.r, bg.g, bg.b),
        "the clear colour is {} and the picture shows #{:02x}{:02x}{:02x}",
        bg.to_hex(),
        pixels[0],
        pixels[1],
        pixels[2]
    );
}
