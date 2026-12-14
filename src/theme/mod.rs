//! The colours the window draws, loaded from tokens files.
//!
//! There is no colour literal in the Rust code: the base looks and the logo tokens are
//! TOML files under `assets/themes/`, read with `include_str!`, and a user theme is
//! another file of the same shape. A theme has two parts that the style guide keeps
//! apart: the interface tokens, which the terminal chrome draws, and the terminal's own
//! ANSI table, which the emulator resolves cells with. See
//! `docs/specs/config-and-theme.md`.
//!
//! The two base looks are not selectable themes of their own. A theme is one of the two
//! looks and, for six of the eight, a leading colour: the chevron, the chevron's three
//! dots and the accent all come from the brand's own table in `logo/trybit-theme.css`.
//! The plain dark and light looks have no leading colour, so their accent is one of the
//! look's own neutral shades.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::colour::Colour;

/// The dark look's tokens: the base every dark theme is built on.
pub const DARK_LOOK: &str = include_str!("../../assets/themes/trybit-dark.toml");
/// The light look's tokens: the base every light theme is built on.
pub const LIGHT_LOOK: &str = include_str!("../../assets/themes/trybit-light.toml");
/// The logo tokens of every theme, from `logo/trybit-theme.css`.
const LOGO: &str = include_str!("../../assets/themes/logo.toml");

/// The themes a config may name: one dark and one light look, and three leading colours
/// for each. The plain pair leads with a neutral shade.
pub const PROJECT: [&str; 8] = [
    "dark",
    "dark-red",
    "dark-green",
    "dark-blue",
    "light",
    "light-red",
    "light-green",
    "light-blue",
];

/// The order of the 16 ANSI colours, as the terminal numbers them.
pub const ANSI_NAMES: [&str; 16] = [
    "black",
    "red",
    "green",
    "yellow",
    "blue",
    "magenta",
    "cyan",
    "white",
    "bright_black",
    "bright_red",
    "bright_green",
    "bright_yellow",
    "bright_blue",
    "bright_magenta",
    "bright_cyan",
    "bright_white",
];

/// One theme: a name, the interface tokens, the terminal's colours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    pub name: String,
    pub ui: Ui,
    pub terminal: Terminal,
    /// ANSI 0 to 15, in the order of `ANSI_NAMES`.
    pub ansi: [Colour; 16],
}

/// The interface tokens of `logo/trybit-theme.css` and the style guide's table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ui {
    pub bg: Colour,
    pub surface: Colour,
    pub surface_2: Colour,
    pub text: Colour,
    pub text_muted: Colour,
    pub border: Colour,
    pub accent: Colour,
    pub accent_contrast: Colour,
    pub danger: Colour,
    pub success: Colour,
    pub warning: Colour,
    pub chev: Colour,
    pub led1: Colour,
    pub led2: Colour,
    pub led3: Colour,
}

/// The terminal's own four colours; the 16 palette entries are beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terminal {
    pub foreground: Colour,
    pub background: Colour,
    pub cursor: Colour,
    /// Drawn behind selected text; `Colour::blend` applies it at `SELECTION_ALPHA`.
    pub selection: Colour,
}

/// How much of the selection colour covers the cell under it.
pub const SELECTION_ALPHA: f32 = 0.5;

impl Default for Theme {
    fn default() -> Self {
        Self::builtin("dark").expect("the default theme is built in")
    }
}

impl Theme {
    /// The names `theme = "..."` accepts without a file path.
    pub fn names() -> Vec<&'static str> {
        PROJECT.to_vec()
    }

    /// The words the settings panel shows for a theme name.
    pub fn label(name: &str) -> &str {
        match name {
            "dark" => "Dark",
            "dark-red" => "Dark, red lead",
            "dark-green" => "Dark, green lead",
            "dark-blue" => "Dark, blue lead",
            "light" => "Light",
            "light-red" => "Light, red lead",
            "light-green" => "Light, green lead",
            "light-blue" => "Light, blue lead",
            other => other,
        }
    }

    /// A built-in theme by name. A theme with a leading colour takes its chevron, its
    /// three dots and its accent from the brand's table, so the leading colour stays in
    /// the theme's own palette rather than beside it. The plain pair keeps the neutral
    /// chevron, and its accent is the look's muted text: a shade, not a colour.
    pub fn builtin(name: &str) -> Option<Self> {
        let (base, lead) = match name {
            "dark" => (DARK_LOOK, false),
            "light" => (LIGHT_LOOK, false),
            _ => {
                let (look, lead) = name.split_once('-')?;
                if !matches!(lead, "red" | "green" | "blue") {
                    return None;
                }
                match look {
                    "dark" => (DARK_LOOK, true),
                    "light" => (LIGHT_LOOK, true),
                    _ => return None,
                }
            }
        };
        let mut theme = Self::parse(base).ok()?;
        let logo = logo(name)?;
        theme.name = Self::label(name).to_string();
        theme.ui.chev = logo.chev;
        theme.ui.led1 = logo.led1;
        theme.ui.led2 = logo.led2;
        theme.ui.led3 = logo.led3;
        if lead {
            theme.ui.accent = logo.chev;
            theme.ui.accent_contrast = ink(logo.chev);
        } else {
            theme.ui.accent = theme.ui.text_muted;
            theme.ui.accent_contrast = theme.ui.bg;
        }
        Some(theme)
    }

    /// Reads `theme = "..."`: a theme name, or a file path relative to `dir`.
    pub fn load(choice: &str, dir: &std::path::Path) -> Result<Self, String> {
        if Self::names().contains(&choice) {
            return Self::builtin(choice).ok_or_else(|| format!("theme {choice}: broken built-in"));
        }
        let path = dir.join(choice);
        let text = std::fs::read_to_string(&path)
            .map_err(|err| format!("theme {}: {err}", path.display()))?;
        Self::parse(&text).map_err(|err| format!("theme {}: {err}", path.display()))
    }

    /// Parses one theme file. Every colour it names is required, so a theme that
    /// loses a token fails here and not at the first frame.
    pub fn parse(text: &str) -> Result<Self, String> {
        let raw: RawTheme =
            toml::from_str(text).map_err(|err| format!("cannot read the theme: {err}"))?;
        let ui = &raw.ui;
        let terminal = &raw.terminal;
        let ansi = &raw.ansi;
        Ok(Self {
            name: raw.name,
            ui: Ui {
                bg: hex("ui.bg", &ui.bg)?,
                surface: hex("ui.surface", &ui.surface)?,
                surface_2: hex("ui.surface_2", &ui.surface_2)?,
                text: hex("ui.text", &ui.text)?,
                text_muted: hex("ui.text_muted", &ui.text_muted)?,
                border: hex("ui.border", &ui.border)?,
                accent: hex("ui.accent", &ui.accent)?,
                accent_contrast: hex("ui.accent_contrast", &ui.accent_contrast)?,
                danger: hex("ui.danger", &ui.danger)?,
                success: hex("ui.success", &ui.success)?,
                warning: hex("ui.warning", &ui.warning)?,
                chev: hex("ui.chev", &ui.chev)?,
                led1: hex("ui.led1", &ui.led1)?,
                led2: hex("ui.led2", &ui.led2)?,
                led3: hex("ui.led3", &ui.led3)?,
            },
            terminal: Terminal {
                foreground: hex("terminal.foreground", &terminal.foreground)?,
                background: hex("terminal.background", &terminal.background)?,
                cursor: hex("terminal.cursor", &terminal.cursor)?,
                selection: hex("terminal.selection", &terminal.selection)?,
            },
            ansi: [
                hex("ansi.black", &ansi.black)?,
                hex("ansi.red", &ansi.red)?,
                hex("ansi.green", &ansi.green)?,
                hex("ansi.yellow", &ansi.yellow)?,
                hex("ansi.blue", &ansi.blue)?,
                hex("ansi.magenta", &ansi.magenta)?,
                hex("ansi.cyan", &ansi.cyan)?,
                hex("ansi.white", &ansi.white)?,
                hex("ansi.bright_black", &ansi.bright_black)?,
                hex("ansi.bright_red", &ansi.bright_red)?,
                hex("ansi.bright_green", &ansi.bright_green)?,
                hex("ansi.bright_yellow", &ansi.bright_yellow)?,
                hex("ansi.bright_blue", &ansi.bright_blue)?,
                hex("ansi.bright_magenta", &ansi.bright_magenta)?,
                hex("ansi.bright_cyan", &ansi.bright_cyan)?,
                hex("ansi.bright_white", &ansi.bright_white)?,
            ],
        })
    }
}

/// The brand's four logo colours for a theme name.
fn logo(name: &str) -> Option<Logo> {
    let file: BTreeMap<String, RawLogo> = toml::from_str(LOGO).ok()?;
    let logo = file.get(name)?;
    Some(Logo {
        chev: hex("logo.chev", &logo.chev).ok()?,
        led1: hex("logo.led1", &logo.led1).ok()?,
        led2: hex("logo.led2", &logo.led2).ok()?,
        led3: hex("logo.led3", &logo.led3).ok()?,
    })
}

/// The four logo colours of one theme.
struct Logo {
    chev: Colour,
    led1: Colour,
    led2: Colour,
    led3: Colour,
}

fn hex(token: &str, text: &str) -> Result<Colour, String> {
    Colour::from_hex(&format!("theme.{token}"), text)
}

/// The ink a colour needs on it: whichever of black and white has more contrast. The
/// profile popup's preview asks for it too, so a tile's icon is drawn the way the tile
/// draws it.
pub(crate) fn ink(background: Colour) -> Colour {
    let channel = |value: u8| {
        let value = f32::from(value) / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    let luma = 0.2126 * channel(background.r)
        + 0.7152 * channel(background.g)
        + 0.0722 * channel(background.b);
    let white = 1.05 / (luma + 0.05);
    let black = (luma + 0.05) / 0.05;
    if black >= white {
        Colour::BLACK
    } else {
        Colour::WHITE
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLogo {
    chev: String,
    led1: String,
    led2: String,
    led3: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTheme {
    name: String,
    ui: RawUi,
    terminal: RawTerminal,
    ansi: RawAnsi,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUi {
    bg: String,
    surface: String,
    surface_2: String,
    text: String,
    text_muted: String,
    border: String,
    accent: String,
    accent_contrast: String,
    danger: String,
    success: String,
    warning: String,
    chev: String,
    led1: String,
    led2: String,
    led3: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTerminal {
    foreground: String,
    background: String,
    cursor: String,
    selection: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAnsi {
    black: String,
    red: String,
    green: String,
    yellow: String,
    blue: String,
    magenta: String,
    cyan: String,
    white: String,
    bright_black: String,
    bright_red: String,
    bright_green: String,
    bright_yellow: String,
    bright_blue: String,
    bright_magenta: String,
    bright_cyan: String,
    bright_white: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_parses_and_has_all_tokens() {
        for name in Theme::names() {
            let theme = Theme::builtin(name).unwrap_or_else(|| panic!("{name} does not parse"));
            assert!(!theme.name.is_empty());
            assert_eq!(theme.ansi.len(), 16);
        }
    }

    #[test]
    fn a_missing_token_fails_with_its_name() {
        let text = DARK_LOOK.replacen("surface = ", "surfaces = ", 1);
        let err = Theme::parse(&text).unwrap_err();
        assert!(err.contains("surface"), "{err}");
    }

    #[test]
    fn a_bad_hex_fails_with_its_token() {
        // Corrupt a token without spelling a colour out in the code. The border is used
        // once in the file, so the shortened value lands on that token alone.
        let border = Theme::builtin("dark").expect("theme").ui.border.to_hex();
        let text = DARK_LOOK.replace(&border.to_uppercase(), &border[..border.len() - 1]);
        let err = Theme::parse(&text).unwrap_err();
        assert!(err.contains("ui.border"), "{err}");
    }

    #[test]
    fn the_default_is_the_first_theme() {
        assert_eq!(Theme::default().name, "Dark");
    }

    #[test]
    fn a_plain_theme_leads_with_a_shade_and_a_coloured_one_with_its_colour() {
        let dark = Theme::builtin("dark").expect("dark");
        assert_eq!(dark.ui.accent, dark.ui.text_muted, "a shade, not a colour");
        let red = Theme::builtin("dark-red").expect("dark-red");
        assert_eq!(red.ui.chev, red.ui.accent, "the lead is the chevron");
        assert_ne!(red.ui.accent, red.ui.text_muted);
    }
}
