//! The theme files and the rule that keeps colours in them.

use std::path::{Path, PathBuf};

use trybit_terminal::theme::{Theme, ANSI_NAMES, DARK_LOOK};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read the source tree") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn every_theme_parses_and_covers_the_sixteen_ansi_colours() {
    assert_eq!(Theme::names().len(), 8, "one look, or one look and a lead");
    for name in Theme::names() {
        let theme = Theme::builtin(name).unwrap_or_else(|| panic!("{name} does not parse"));
        assert_eq!(theme.ansi.len(), ANSI_NAMES.len());
        assert!(!theme.name.is_empty());
    }
}

#[test]
fn a_theme_missing_a_token_is_refused() {
    let text = DARK_LOOK.replace("led3 =", "led_3 =");
    let err = Theme::parse(&text).unwrap_err();
    assert!(err.contains("led_3") || err.contains("led3"), "{err}");
}

#[test]
fn no_colour_literal_lives_outside_the_colour_type() {
    // The rule from the style guide: colours come from a tokens file, and the only
    // Rust file that may spell one out is the colour type itself.
    let root = Path::new("src");
    let mut files = Vec::new();
    rust_files(root, &mut files);
    let mut found = Vec::new();
    for path in files {
        if path.ends_with("src/colour.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read");
        for (number, line) in text.lines().enumerate() {
            let hash = line.match_indices('#').any(|(at, _)| {
                let rest = &line[at + 1..at + 1 + 6.min(line.len() - at - 1)];
                rest.len() == 6 && rest.chars().all(|c| c.is_ascii_hexdigit())
            });
            let literal = line
                .split(|c: char| !c.is_ascii_hexdigit() && c != 'x')
                .any(|word| {
                    word.len() == 8
                        && word.starts_with("0x")
                        && word[2..].chars().all(|c| c.is_ascii_hexdigit())
                });
            if hash || literal {
                found.push(format!(
                    "{}:{}: {}",
                    path.display(),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(
        found.is_empty(),
        "colours belong in assets/themes/*.toml, not in the code:\n{}",
        found.join("\n")
    );
}

/// WCAG relative luminance of a colour, for the contrast check below.
fn luminance(colour: trybit_terminal::emulator::Colour) -> f64 {
    // The bytes are sRGB, and WCAG contrast is defined on sRGB, so the transfer function
    // is applied here. `rgba_f64` is already linear for the renderer and would apply it
    // twice.
    let channel = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(colour.r) + 0.7152 * channel(colour.g) + 0.0722 * channel(colour.b)
}

fn contrast(a: trybit_terminal::emulator::Colour, b: trybit_terminal::emulator::Colour) -> f64 {
    let (light, dark) = {
        let (a, b) = (luminance(a), luminance(b));
        if a >= b {
            (a, b)
        } else {
            (b, a)
        }
    };
    (light + 0.05) / (dark + 0.05)
}

/// The approved palette is readable: text on both surfaces is well above the 4.5:1
/// minimum, the accent carries its own contrasting text, and the border shows against
/// the background without competing with the text.
#[test]
fn the_palette_keeps_its_contrast() {
    for name in Theme::names() {
        let theme = Theme::builtin(name).unwrap();
        let ui = &theme.ui;
        assert!(
            contrast(ui.text, ui.bg) >= 7.0,
            "{name}: text on bg is {:.1}:1",
            contrast(ui.text, ui.bg)
        );
        assert!(
            contrast(ui.text, ui.surface) >= 7.0,
            "{name}: text on surface is {:.1}:1",
            contrast(ui.text, ui.surface)
        );
        assert!(
            contrast(ui.text_muted, ui.surface) >= 4.5,
            "{name}: muted text on surface is {:.1}:1",
            contrast(ui.text_muted, ui.surface)
        );
        assert!(
            contrast(ui.accent_contrast, ui.accent) >= 4.5,
            "{name}: label on the accent is {:.1}:1",
            contrast(ui.accent_contrast, ui.accent)
        );
        assert!(
            contrast(ui.border, ui.bg) >= 1.3,
            "{name}: the border separates at {:.2}:1",
            contrast(ui.border, ui.bg)
        );
    }
}

/// The cells are readable too: the chrome check above says nothing about ANSI colours on
/// the terminal background, and a theme could ship grey on grey.
#[test]
fn the_terminal_palette_stays_visible_on_its_background() {
    for name in Theme::names() {
        let theme = Theme::builtin(name).unwrap();
        let background = theme.terminal.background;
        assert!(
            contrast(theme.terminal.foreground, background) >= 4.5,
            "{name}: the foreground is {:.1}:1 on the terminal background",
            contrast(theme.terminal.foreground, background)
        );
        for (index, colour) in theme.ansi.iter().enumerate() {
            // ANSI 0 is black: black text on a black background is invisible by design.
            if index == 0 {
                continue;
            }
            assert!(
                contrast(*colour, background) >= 2.5,
                "{name}: ANSI {index} {} is only {:.2}:1 on the terminal background",
                colour.to_hex(),
                contrast(*colour, background)
            );
        }
    }
}
