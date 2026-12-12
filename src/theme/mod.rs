//! The colours the window draws, loaded from one tokens file.
//!
//! There is no colour literal in the Rust code: the built-in themes are TOML files
//! under `assets/themes/`, read with `include_str!`, and a user theme is another
//! file of the same shape. A theme has two parts that the style guide keeps apart:
//! the interface tokens, which the terminal chrome draws, and the terminal's own
//! ANSI table, which the emulator resolves cells with. See `docs/specs/config-and-theme.md`.

use serde::Deserialize;

use crate::colour::Colour;

/// The built-in themes. The first one is the default.
pub const BUILTINS: [(&str, &str); 2] = [
    (
        "trybit-dark",
        include_str!("../../assets/themes/trybit-dark.toml"),
    ),
    (
        "classic-dark",
        include_str!("../../assets/themes/classic-dark.toml"),
    ),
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

/// The interface tokens of `docs/logo/trybit-theme.css` and the style guide's table.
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
        Self::builtin("trybit-dark").expect("the default theme is built in")
    }
}

impl Theme {
    /// The names `theme = "..."` accepts without a file path.
    pub fn names() -> Vec<&'static str> {
        BUILTINS.iter().map(|(name, _)| *name).collect()
    }

    /// A built-in theme by name.
    pub fn builtin(name: &str) -> Option<Self> {
        let (_, text) = BUILTINS.iter().find(|(builtin, _)| *builtin == name)?;
        Self::parse(text).ok()
    }

    /// Reads `theme = "..."`: a built-in name, or a file path relative to `dir`.
    pub fn load(choice: &str, dir: &std::path::Path) -> Result<Self, String> {
        if BUILTINS.iter().any(|(name, _)| *name == choice) {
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

fn hex(token: &str, text: &str) -> Result<Colour, String> {
    Colour::from_hex(&format!("theme.{token}"), text)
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
    fn every_builtin_parses_and_has_all_tokens() {
        for name in Theme::names() {
            let theme = Theme::builtin(name).unwrap_or_else(|| panic!("{name} does not parse"));
            assert!(!theme.name.is_empty());
            assert_eq!(theme.ansi.len(), 16);
        }
    }

    #[test]
    fn a_missing_token_fails_with_its_name() {
        let text = BUILTINS[0].1.replacen("surface = ", "surfaces = ", 1);
        let err = Theme::parse(&text).unwrap_err();
        assert!(err.contains("surface"), "{err}");
    }

    #[test]
    fn a_bad_hex_fails_with_its_token() {
        // Corrupt the accent without spelling a colour out in the code.
        let accent = Theme::builtin("trybit-dark")
            .expect("theme")
            .ui
            .accent
            .to_hex();
        let text = BUILTINS[0]
            .1
            .replace(&accent.to_uppercase(), &accent[..accent.len() - 1]);
        let err = Theme::parse(&text).unwrap_err();
        assert!(err.contains("ui.accent"), "{err}");
    }

    #[test]
    fn the_default_is_the_first_builtin() {
        assert_eq!(Theme::default().name, "TryBit dark");
    }
}
