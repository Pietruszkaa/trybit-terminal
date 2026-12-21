//! The configuration file: one TOML file in `~/.config/trybit/terminal/`.
//!
//! Every default is a key in `assets/config.toml`, which is written on first run, so a
//! user can read and change every choice the app makes. A file that does not parse is
//! reported and the last good values stay in force; it never stops the terminal.

pub mod watch;

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::colour::Colour;
use crate::keys::{Action, Chord, Keys};
use crate::theme::Theme;

/// The file written on first run. It is the same defaults `Config::default()` gives.
pub const DEFAULT_TOML: &str = include_str!("../../assets/config.toml");

/// The smallest and largest font size the config accepts, in pixels.
pub const FONT_SIZE: std::ops::RangeInclusive<f32> = 6.0..=48.0;
/// The font weights the config accepts, the same 100 to 900 Tabby offers.
pub const FONT_WEIGHT: std::ops::RangeInclusive<u16> = 100..=900;
/// The largest border the window keeps around the grid, in logical pixels.
pub const MARGIN: std::ops::RangeInclusive<u32> = 0..=64;
/// The largest scrollback the config accepts, in lines.
pub const SCROLLBACK: std::ops::RangeInclusive<usize> = 0..=50_000;
/// The languages the interface can show. English is the only one until translations
/// arrive after the first release.
pub const LANGUAGES: [&str; 1] = ["en"];

/// How the status bar draws the machine's numbers: a percentage beside each icon, or a
/// small bar that fills with the share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum StatusStyle {
    /// `42%`: the share as a number.
    #[default]
    Percent,
    /// A bar that fills with the share, which reads at a glance.
    Bars,
}

impl StatusStyle {
    /// The mode a config value names, or `None` when it names no mode.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.trim().to_lowercase().as_str() {
            "percent" | "percents" | "numbers" => Self::Percent,
            "bar" | "bars" => Self::Bars,
            _ => return None,
        })
    }

    /// The word the file writes for this style.
    pub fn name(self) -> &'static str {
        match self {
            Self::Percent => "percent",
            Self::Bars => "bars",
        }
    }

    /// The style that follows this one.
    pub fn next(self) -> Self {
        match self {
            Self::Percent => Self::Bars,
            Self::Bars => Self::Percent,
        }
    }

    /// The style before this one.
    pub fn previous(self) -> Self {
        self.next()
    }
}

/// The edge the sidebar rail sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum SidebarSide {
    #[default]
    Right,
    Left,
}

impl SidebarSide {
    /// The side a config value names, or `None` when it names neither edge.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.trim().to_lowercase().as_str() {
            "right" => Self::Right,
            "left" => Self::Left,
            _ => return None,
        })
    }

    /// The word the file writes for this side.
    pub fn name(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Left => "left",
        }
    }
}

/// How the terminal draws its cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum CursorStyle {
    #[default]
    Block,
    Bar,
    Underline,
}

impl CursorStyle {
    /// The style a config value names, or `None` when it names no style.
    pub fn named(name: &str) -> Option<Self> {
        Some(match name.trim().to_lowercase().as_str() {
            "block" => Self::Block,
            "bar" | "vertical" | "line" => Self::Bar,
            "underline" | "underscore" => Self::Underline,
            _ => return None,
        })
    }

    /// The word the file writes for this style.
    pub fn name(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Bar => "bar",
            Self::Underline => "underline",
        }
    }

    /// The next style in the ring the settings row walks.
    pub fn next(self) -> Self {
        match self {
            Self::Block => Self::Bar,
            Self::Bar => Self::Underline,
            Self::Underline => Self::Block,
        }
    }

    /// The style before this one in the same ring.
    pub fn previous(self) -> Self {
        match self {
            Self::Block => Self::Underline,
            Self::Bar => Self::Block,
            Self::Underline => Self::Bar,
        }
    }
}

/// The modifier choices for opening a link with a click. Empty means no key is needed.
pub const LINK_KEYS: [&str; 8] = [
    "",
    "Ctrl",
    "Shift",
    "Alt",
    "Ctrl+Shift",
    "Ctrl+Alt",
    "Shift+Alt",
    "Ctrl+Shift+Alt",
];

/// Reads a link modifier choice into its three held modifiers. Empty is no key.
pub fn parse_link_key(text: &str) -> Option<(bool, bool, bool)> {
    let mut ctrl = false;
    let mut shift = false;
    let mut alt = false;
    for part in text.split('+').map(str::trim) {
        if part.is_empty() {
            continue;
        }
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "shift" => shift = true,
            "alt" | "option" => alt = true,
            _ => return None,
        }
    }
    Some((ctrl, shift, alt))
}

/// The one spelling of a link modifier choice, or `None` when it names no modifier.
pub fn link_key_text(text: &str) -> Option<String> {
    let (ctrl, shift, alt) = parse_link_key(text)?;
    let mut out = Vec::new();
    if ctrl {
        out.push("Ctrl");
    }
    if shift {
        out.push("Shift");
    }
    if alt {
        out.push("Alt");
    }
    Some(out.join("+"))
}

/// Whether the held modifiers satisfy the configured link key.
pub fn link_key_matches(text: &str, ctrl: bool, shift: bool, alt: bool) -> bool {
    parse_link_key(text) == Some((ctrl, shift, alt))
}

/// The look overrides a profile carries. `None` means the global setting is used.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Overrides {
    pub theme: Option<String>,
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    pub font_weight: Option<u16>,
    pub font_bold_family: Option<String>,
    pub font_bold_weight: Option<u16>,
}

/// One profile: a name, what its tab starts, and the tile the sidebar draws.
#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    pub name: String,
    /// The command of a custom profile. Empty when `ssh` is set.
    pub command: String,
    /// The host of an SSH profile, which starts the system `ssh`. `None` for a custom
    /// profile.
    pub ssh: Option<Ssh>,
    /// The Lucide icon name, as written in the file. Empty means the sidebar's fallback.
    pub icon: String,
    /// The tile's background, or `None` for the theme's own.
    pub colour: Option<Colour>,
    /// The theme and font overrides that apply while this profile's pane has the keyboard.
    pub look: Overrides,
}

impl Profile {
    /// The program and its arguments a tab of this profile starts, or `None` when the
    /// profile names nothing to start. `profiles` is the whole list, because an SSH
    /// profile's hops may name another profile rather than spell out a host.
    pub fn start(&self, profiles: &[Profile]) -> Option<(String, Vec<String>)> {
        if let Some(ssh) = &self.ssh {
            return Some(ssh.start(profiles));
        }
        let mut words = self.command.split_whitespace();
        let program = words.next()?.to_string();
        Some((program, words.map(str::to_string).collect()))
    }
}

/// An SSH profile: the host, the user, the port and any hosts the connection goes
/// through. It starts the system's own `ssh`, so `~/.ssh/config` and the agent work as
/// they do at a shell prompt.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Ssh {
    pub host: String,
    pub user: String,
    pub port: u16,
    /// One `user@host`, `host` or profile name per jump, in the order the connection
    /// goes through them.
    pub hops: Vec<String>,
    /// The identity file passed with `-i`. `None` leaves the choice to the system `ssh`,
    /// which reads `~/.ssh/config` and the agent.
    pub key: Option<String>,
    /// The name of the system keyring entry that holds the password. This is a reference,
    /// never the password itself.
    pub password: Option<String>,
}

impl Ssh {
    /// The `ssh` program and its arguments. A hop that names another SSH profile is
    /// written as that profile's own `user@host`, so a chain of hops reads once and is
    /// kept in one place.
    pub fn start(&self, profiles: &[Profile]) -> (String, Vec<String>) {
        let mut args = Vec::new();
        // A changed host key is refused, and a new one asks in the terminal. Passing the
        // policy explicitly keeps a user's config from turning refusal off by accident.
        args.push("-o".to_string());
        args.push("StrictHostKeyChecking=ask".to_string());
        if let Some(key) = self.key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
            args.push("-i".to_string());
            args.push(expand(key));
        }
        if self.port != 0 && self.port != 22 {
            args.push("-p".to_string());
            args.push(self.port.to_string());
        }
        let hops: Vec<String> = self
            .hops
            .iter()
            .map(|hop| hop.trim())
            .filter(|hop| !hop.is_empty())
            .map(
                |hop| match profiles.iter().find(|profile| profile.name == hop) {
                    Some(profile) => profile
                        .ssh
                        .as_ref()
                        .map(|ssh| ssh.target())
                        .unwrap_or_else(|| hop.to_string()),
                    None => hop.to_string(),
                },
            )
            .collect();
        if !hops.is_empty() {
            args.push("-J".to_string());
            args.push(hops.join(","));
        }
        args.push(self.target());
        ("ssh".to_string(), args)
    }

    /// `user@host`, or the host alone when no user is named.
    pub fn target(&self) -> String {
        let host = self.host.trim();
        let user = self.user.trim();
        if user.is_empty() {
            host.to_string()
        } else {
            format!("{user}@{host}")
        }
    }
}

/// A path with a leading `~` written as the home directory, which `ssh` itself would
/// not expand inside an argument.
fn expand(path: &str) -> String {
    let Some(home) = std::env::var_os("HOME") else {
        return path.to_string();
    };
    match path.strip_prefix("~/") {
        Some(rest) => Path::new(&home).join(rest).to_string_lossy().into_owned(),
        None => path.to_string(),
    }
}

/// One saved command: its text, the profiles it shows under, and the chord that runs it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Snippet {
    pub name: String,
    pub text: String,
    /// The profiles it belongs to. More than one is allowed, and then it shows under each.
    /// A name no profile has is a past host: the snippet shows `(gone)` under it, so
    /// deleting a profile writes nothing here.
    pub pins: Vec<String>,
    /// The chord that runs it, as written in the file.
    pub key: Option<String>,
}

/// The settings the window runs on.
#[derive(Debug, Clone)]
pub struct Config {
    /// The theme named in the file, and the theme it resolved to.
    pub theme_name: String,
    pub theme: Theme,
    pub font_family: String,
    pub font_size: f32,
    /// The weight normal text asks of its family, 100 to 900.
    pub font_weight: u16,
    /// The family bold text is drawn in; empty means the normal family.
    pub font_bold_family: String,
    pub font_bold_weight: u16,
    /// How the terminal draws its cursor: block, bar or underline.
    pub cursor_style: CursorStyle,
    /// Whether the cursor blinks. Off keeps it steady.
    pub cursor_blink: bool,
    /// The empty border around the grid, in logical pixels.
    pub margin: u32,
    /// The commands a new terminal can be started with, by name: `[profiles]` in the
    /// config, one entry per profile. Empty when the file names none, and then the
    /// menu starts the same shell as a new terminal.
    pub profiles: Vec<Profile>,
    /// The saved commands: `[snippets]` in the config, one table per snippet. A snippet
    /// pinned to a profile that no longer exists shows `(gone)` in the Snippets group.
    pub snippets: Vec<Snippet>,
    /// Whether the slim sidebar rail is shown.
    pub sidebar: bool,
    /// The edge the sidebar rail sits on.
    pub sidebar_side: SidebarSide,
    /// Whether the first-run onboarding walkthrough is still to be shown. It is set to
    /// false when the walkthrough is dismissed.
    pub onboarding: bool,
    /// The interface language code, one of [`LANGUAGES`].
    pub language: String,
    /// The directory "Export to file" writes to. Empty means beside the program.
    pub export_dir: String,
    pub scrollback: usize,
    /// The mounts the status bar measures. One entry is one disk, so `/home` on the
    /// same filesystem as `/` is not a second, identical row unless it is named here.
    pub disk_mounts: Vec<String>,
    /// Whether the logo is drawn at the left end of the tab bar; false moves the
    /// tabs left into its place.
    pub logo: bool,
    /// Whether each tab label starts with its number, as in `2:shell`.
    pub tab_numbers: bool,
    /// One off switch for the status bar at the bottom, and one per number it shows.
    pub status_bar: bool,
    /// Whether a profile tab closes when its session ends by itself. A connection that
    /// was lost keeps its pane whatever this says: it says so and starts again on the
    /// next key.
    pub close_profile_tabs: bool,
    /// Whether open tabs, splits and scrollback are saved and restored between runs.
    pub restore_session: bool,
    /// The modifier key a click must hold to open a link; empty needs no key.
    pub link_key: String,
    /// Profile names opened most recently, newest first, for the command palette.
    pub recent_profiles: Vec<String>,
    /// The chord each action answers: `[keys]` in the file, one line per action. An
    /// action the table does not name keeps its default chord.
    pub keys: Keys,
    pub status: Status,
    /// Whether the band draws a percentage or a bar for each share.
    pub status_style: StatusStyle,
}

/// What the status bar may show. Every field is a switch, so a slow machine can show
/// only what its owner watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Status {
    pub cpu: bool,
    pub memory: bool,
    pub disk: bool,
    pub network: bool,
    /// The line under a program's `OSC 9;4` progress report.
    pub progress: bool,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            cpu: true,
            memory: true,
            disk: true,
            network: true,
            progress: true,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme_name: "dark".to_string(),
            theme: Theme::default(),
            font_family: crate::font::BUNDLED_FAMILY.to_string(),
            font_size: 14.0,
            font_weight: 400,
            font_bold_family: String::new(),
            font_bold_weight: 700,
            cursor_style: CursorStyle::default(),
            cursor_blink: true,
            margin: 0,
            profiles: Vec::new(),
            snippets: Vec::new(),
            sidebar: true,
            sidebar_side: SidebarSide::default(),
            // Off for a file that lacks the key, so an existing config never sees the
            // walkthrough after an upgrade. The new default file sets it to true.
            onboarding: false,
            language: LANGUAGES[0].to_string(),
            export_dir: String::new(),
            scrollback: 3500,
            disk_mounts: vec!["/".to_string()],
            logo: true,
            tab_numbers: true,
            status_bar: true,
            close_profile_tabs: true,
            restore_session: true,
            link_key: String::new(),
            recent_profiles: Vec::new(),
            keys: Keys::default(),
            status: Status::default(),
            status_style: StatusStyle::default(),
        }
    }
}

impl Config {
    /// The file this program reads: `TRYBIT_TERMINAL_CONFIG` if set, else the
    /// application config directory. `None` when neither can be worked out.
    pub fn path() -> Option<PathBuf> {
        if let Some(path) = std::env::var_os("TRYBIT_TERMINAL_CONFIG") {
            return Some(PathBuf::from(path));
        }
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        Some(base.join("trybit/terminal/config.toml"))
    }

    /// Loads `path`. A missing file, a broken file or a value out of range is an
    /// error with a reason; the caller decides whether to fall back.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|err| format!("cannot read {}: {err}", path.display()))?;
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        Self::parse(&text, dir).map_err(|err| format!("{}: {err}", path.display()))
    }

    /// Parses the file. `dir` is where a theme path resolves from.
    pub fn parse(text: &str, dir: &Path) -> Result<Self, String> {
        let raw: RawConfig =
            toml::from_str(text).map_err(|err| format!("cannot read it: {err}"))?;
        let defaults = Config::default();
        // The old look names are gone. A file that still names one keeps its window,
        // rather than falling back to every default: the name is read as the look it was.
        let theme_name = match raw.theme.unwrap_or(defaults.theme_name).trim() {
            "trybit-dark" | "classic-dark" => "dark".to_string(),
            "trybit-light" => "light".to_string(),
            name => name.to_string(),
        };
        let theme = Theme::load(&theme_name, dir)
            .map_err(|err| format!("{err}; known names: {}", Theme::names().join(", ")))?;
        let font_size = raw.font_size.unwrap_or(defaults.font_size);
        if !FONT_SIZE.contains(&font_size) {
            return Err(format!(
                "font_size {font_size} is outside {} to {}",
                FONT_SIZE.start(),
                FONT_SIZE.end()
            ));
        }
        let font_weight = raw.font_weight.unwrap_or(defaults.font_weight);
        if !FONT_WEIGHT.contains(&font_weight) {
            return Err(format!(
                "font_weight {font_weight} is outside {} to {}",
                FONT_WEIGHT.start(),
                FONT_WEIGHT.end()
            ));
        }
        let font_bold_weight = raw.font_bold_weight.unwrap_or(defaults.font_bold_weight);
        if !FONT_WEIGHT.contains(&font_bold_weight) {
            return Err(format!(
                "font_bold_weight {font_bold_weight} is outside {} to {}",
                FONT_WEIGHT.start(),
                FONT_WEIGHT.end()
            ));
        }
        let cursor_style = match raw.cursor_style.as_deref() {
            Some(name) => CursorStyle::named(name)
                .ok_or_else(|| format!("cursor_style: '{name}' is not block, bar or underline"))?,
            None => defaults.cursor_style,
        };
        let cursor_blink = raw.cursor_blink.unwrap_or(defaults.cursor_blink);
        let margin = raw.margin.unwrap_or(defaults.margin);
        if !MARGIN.contains(&margin) {
            return Err(format!(
                "margin {margin} is outside {} to {}",
                MARGIN.start(),
                MARGIN.end()
            ));
        }
        let scrollback = raw.scrollback.unwrap_or(defaults.scrollback);
        if !SCROLLBACK.contains(&scrollback) {
            return Err(format!(
                "scrollback {scrollback} is outside {} to {}",
                SCROLLBACK.start(),
                SCROLLBACK.end()
            ));
        }
        let disk_mounts = raw
            .status
            .disk_mounts
            .unwrap_or(defaults.disk_mounts)
            .into_iter()
            .map(|mount| mount.trim().to_string())
            .filter(|mount| !mount.is_empty())
            .collect::<Vec<_>>();
        for mount in &disk_mounts {
            if !mount.starts_with('/') {
                return Err(format!(
                    "disk_mounts: {mount} is not a path from the root, so it names no mount"
                ));
            }
        }
        let link_key = match raw.ui.link_key.as_deref() {
            Some(text) => link_key_text(text).ok_or_else(|| {
                format!("ui.link_key: '{text}' is not a modifier such as Ctrl or Ctrl+Shift")
            })?,
            None => defaults.link_key,
        };
        let mut recent_profiles = Vec::new();
        for name in raw.ui.recent_profiles.unwrap_or_default() {
            let name = name.trim().to_string();
            if !name.is_empty() && !recent_profiles.contains(&name) {
                recent_profiles.push(name);
            }
        }
        recent_profiles.truncate(12);
        let export_dir = raw
            .export_dir
            .unwrap_or(defaults.export_dir)
            .trim()
            .to_string();
        if !export_dir.is_empty() && !export_dir.starts_with('/') && !export_dir.starts_with('~') {
            return Err(format!(
                "export_dir '{export_dir}' is not a path from the root or from ~"
            ));
        }
        // The old `sidebar = "folded"` and `sidebar_width` keys are still read: the
        // three modes are gone, one slim rail stays, and a string value keeps it shown.
        let sidebar = match raw.ui.sidebar {
            Some(RawSidebar::Shown(on)) => on,
            Some(RawSidebar::Legacy(_)) | None => defaults.sidebar,
        };
        let sidebar_side = match raw.ui.sidebar_side.as_deref() {
            Some(name) => SidebarSide::named(name)
                .ok_or_else(|| format!("ui.sidebar_side: '{name}' must be right or left"))?,
            None => defaults.sidebar_side,
        };
        let onboarding = raw.ui.onboarding.unwrap_or(defaults.onboarding);
        let language = raw.language.unwrap_or(defaults.language);
        if !LANGUAGES.contains(&language.as_str()) {
            return Err(format!(
                "language: '{language}' is not one of {}",
                LANGUAGES.join(", ")
            ));
        }
        let mut profiles = Vec::with_capacity(raw.profiles.len());
        for (name, raw) in raw.profiles {
            let name = name.trim().to_string();
            let (command, ssh, icon, colour, look) = match raw {
                RawProfile::Command(command) => {
                    (command, None, String::new(), None, Overrides::default())
                }
                RawProfile::Detail(detail) => {
                    let detail = *detail;
                    let colour = match detail.colour.as_deref().map(str::trim) {
                        Some(text) if !text.is_empty() => {
                            Some(Colour::from_hex(&format!("profiles.{name}.colour"), text)?)
                        }
                        _ => None,
                    };
                    let look = Overrides {
                        theme: clean(detail.theme),
                        font_family: clean(detail.font_family),
                        font_size: detail.font_size,
                        font_weight: detail.font_weight,
                        font_bold_family: clean(detail.font_bold_family),
                        font_bold_weight: detail.font_bold_weight,
                    };
                    if let Some(size) = look.font_size {
                        if !FONT_SIZE.contains(&size) {
                            return Err(format!(
                                "profiles.{name}.font_size {size} is outside {} to {}",
                                FONT_SIZE.start(),
                                FONT_SIZE.end()
                            ));
                        }
                    }
                    if let Some(weight) = look.font_weight {
                        if !FONT_WEIGHT.contains(&weight) {
                            return Err(format!(
                                "profiles.{name}.font_weight {weight} is outside {} to {}",
                                FONT_WEIGHT.start(),
                                FONT_WEIGHT.end()
                            ));
                        }
                    }
                    if let Some(weight) = look.font_bold_weight {
                        if !FONT_WEIGHT.contains(&weight) {
                            return Err(format!(
                                "profiles.{name}.font_bold_weight {weight} is outside {} to {}",
                                FONT_WEIGHT.start(),
                                FONT_WEIGHT.end()
                            ));
                        }
                    }
                    let ssh = detail.ssh.map(|ssh| Ssh {
                        host: ssh.host.trim().to_string(),
                        user: ssh.user.unwrap_or_default().trim().to_string(),
                        port: ssh.port.unwrap_or(22),
                        hops: ssh
                            .hops
                            .unwrap_or_default()
                            .into_iter()
                            .map(|hop| hop.trim().to_string())
                            .filter(|hop| !hop.is_empty())
                            .collect(),
                        key: ssh
                            .key
                            .as_deref()
                            .map(str::trim)
                            .filter(|key| !key.is_empty())
                            .map(str::to_string),
                        password: ssh
                            .password
                            .as_deref()
                            .map(str::trim)
                            .filter(|entry| !entry.is_empty())
                            .map(str::to_string),
                    });
                    (
                        detail.command.unwrap_or_default(),
                        ssh,
                        detail.icon.unwrap_or_default().trim().to_string(),
                        colour,
                        look,
                    )
                }
            };
            let command = command.trim().to_string();
            if ssh.is_some() && !command.is_empty() {
                return Err(format!(
                    "profiles: '{name}' sets both command and ssh; choose one"
                ));
            }
            let starts =
                ssh.as_ref().is_some_and(|ssh| !ssh.host.is_empty()) || !command.is_empty();
            if name.is_empty() || !starts {
                return Err(format!(
                    "profiles: '{name}' names no command and no host, so it would start nothing"
                ));
            }
            profiles.push(Profile {
                name,
                command,
                ssh,
                icon,
                colour,
                look,
            });
        }
        let mut snippets = Vec::with_capacity(raw.snippets.len());
        for (name, raw) in raw.snippets {
            let name = name.trim().to_string();
            let (text, mut pins, key) = match raw {
                RawSnippet::Text(text) => (text, Vec::new(), None),
                RawSnippet::Detail(detail) => (
                    detail.text,
                    detail.profiles,
                    detail
                        .key
                        .as_deref()
                        .map(str::trim)
                        .filter(|key| !key.is_empty())
                        .map(str::to_string),
                ),
            };
            let text = text.trim_end().to_string();
            if name.is_empty() || text.trim().is_empty() {
                return Err(format!(
                    "snippets: '{name}' has no text, so it would type nothing"
                ));
            }
            // A pin is a profile name: the same name twice is the same pin.
            pins = pins
                .into_iter()
                .map(|pin| pin.trim().to_string())
                .filter(|pin| !pin.is_empty())
                .collect();
            pins.sort();
            pins.dedup();
            // A chord is kept in one spelling, so two snippets that ask for the same key
            // compare as the same text.
            let key = match key {
                Some(key) => Some(
                    Chord::parse(&key)
                        .ok_or_else(|| {
                            format!("snippets: '{name}' asks for '{key}', which is not a chord")
                        })?
                        .text(),
                ),
                None => None,
            };
            snippets.push(Snippet {
                name,
                text,
                pins,
                key,
            });
        }
        // The keys: an action the table does not name keeps its default chord. Two actions
        // on one chord are refused, because one of them would never run.
        let mut keys = Keys::default();
        for (action, text) in raw.keys.pairs() {
            let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) else {
                continue;
            };
            let chord = Chord::parse(text)
                .ok_or_else(|| format!("keys.{}: '{text}' is not a chord", action.name()))?;
            keys.set(action, chord.text());
        }
        for action in Action::ALL {
            if let Some(other) = keys.holder(keys.chord(action), action) {
                return Err(format!(
                    "keys.{}: '{}' is already keys.{}",
                    action.name(),
                    keys.chord(action),
                    other.name()
                ));
            }
        }
        // A chord answers one thing: a snippet's key may not take a window action's chord.
        // Two snippets may share a key only when both are pinned to separate profiles and
        // share no pin; a global snippet runs everywhere, so it conflicts with any other.
        for (index, snippet) in snippets.iter().enumerate() {
            let Some(key) = &snippet.key else {
                continue;
            };
            if let Some(action) = keys.action(key) {
                return Err(format!(
                    "snippets: '{}' asks for {key}, which is keys.{}",
                    snippet.name,
                    action.name()
                ));
            }
            if let Some(other) = snippets[..index].iter().find(|other| {
                other
                    .key
                    .as_deref()
                    .is_some_and(|held| Chord::same(held, key))
                    && share_pins(&other.pins, &snippet.pins)
            }) {
                return Err(format!(
                    "snippets: '{}' and '{}' both ask for {key}",
                    other.name, snippet.name
                ));
            }
        }

        Ok(Self {
            theme_name,
            theme,
            font_family: raw.font_family.unwrap_or(defaults.font_family),
            font_size,
            font_weight,
            font_bold_family: raw.font_bold_family.unwrap_or(defaults.font_bold_family),
            font_bold_weight,
            cursor_style,
            cursor_blink,
            margin,
            profiles,
            snippets,
            sidebar,
            sidebar_side,
            onboarding,
            language,
            export_dir,
            scrollback,
            disk_mounts,
            logo: raw.ui.logo.unwrap_or(defaults.logo),
            tab_numbers: raw.ui.tab_numbers.unwrap_or(defaults.tab_numbers),
            status_bar: raw.ui.status_bar.unwrap_or(defaults.status_bar),
            close_profile_tabs: raw
                .ui
                .close_profile_tabs
                .unwrap_or(defaults.close_profile_tabs),
            restore_session: raw.ui.restore_session.unwrap_or(defaults.restore_session),
            link_key,
            recent_profiles,
            keys,
            status: Status {
                cpu: raw.status.cpu.unwrap_or(defaults.status.cpu),
                memory: raw.status.memory.unwrap_or(defaults.status.memory),
                disk: raw.status.disk.unwrap_or(defaults.status.disk),
                network: raw.status.network.unwrap_or(defaults.status.network),
                progress: raw.status.progress.unwrap_or(defaults.status.progress),
            },
            status_style: match raw.status.style.as_deref() {
                Some(name) => StatusStyle::named(name)
                    .ok_or_else(|| format!("status.style: '{name}' is not percent or bars"))?,
                None => defaults.status_style,
            },
        })
    }

    /// This config, with the font of `old`. The caller uses it when a font change did not
    /// build: the window still shows the old font, so the config must not record the new
    /// one, and the file and the window say the same thing.
    pub fn keep_font_of(self, old: &Config) -> Config {
        Config {
            font_family: old.font_family.clone(),
            font_size: old.font_size,
            font_weight: old.font_weight,
            font_bold_family: old.font_bold_family.clone(),
            font_bold_weight: old.font_bold_weight,
            ..self
        }
    }

    /// The four things the font layer asks for, in one value the renderer takes.
    pub fn fonts(&self) -> crate::font::Fonts {
        crate::font::Fonts {
            family: self.font_family.clone(),
            weight: self.font_weight,
            bold_family: self.font_bold_family.clone(),
            bold_weight: self.font_bold_weight,
        }
    }

    /// What the app starts with: the file if it is there and good, a written default
    /// on first run, and the defaults with a message otherwise.
    pub fn load_or_first_run(path: &Path) -> (Self, Option<String>) {
        match Self::load(path) {
            Ok(config) => (config, None),
            Err(err) if !path.exists() => match Self::write_default(path) {
                Ok(()) => {
                    // The new default file turns the first-run walkthrough on; the
                    // in-memory default keeps it off for files that lack the key.
                    let dir = path.parent().unwrap_or_else(|| Path::new("."));
                    let config = Self::parse(DEFAULT_TOML, dir).unwrap_or_default();
                    (
                        config,
                        Some(format!("no config yet, wrote {}", path.display())),
                    )
                }
                Err(write) => (Config::default(), Some(format!("{err}; and {write}"))),
            },
            Err(err) => (Config::default(), Some(err)),
        }
    }

    /// This config as a TOML file, in the shape `assets/config.toml` has: the settings
    /// the panel changed, and every profile as a table.
    pub fn to_toml(&self) -> String {
        use std::fmt::Write as _;

        let mut out = String::new();
        out.push_str(
            "# TryBit Terminal. The settings panel and the profiles rail write this file,\n\
             # so a comment written in it does not survive that write.\n\n",
        );
        let _ = writeln!(out, "theme = {}", text(&self.theme_name));
        let _ = writeln!(out, "language = {}", text(&self.language));
        let _ = writeln!(out, "font_family = {}", text(&self.font_family));
        let _ = writeln!(out, "font_size = {}", self.font_size);
        let _ = writeln!(out, "font_weight = {}", self.font_weight);
        let _ = writeln!(out, "font_bold_family = {}", text(&self.font_bold_family));
        let _ = writeln!(out, "font_bold_weight = {}", self.font_bold_weight);
        let _ = writeln!(out, "cursor_style = {}", text(self.cursor_style.name()));
        let _ = writeln!(out, "cursor_blink = {}", self.cursor_blink);
        let _ = writeln!(out, "margin = {}", self.margin);
        let _ = writeln!(out, "export_dir = {}", text(&self.export_dir));
        let _ = writeln!(out, "scrollback = {}", self.scrollback);
        let mut names: Vec<&Profile> = self.profiles.iter().collect();
        names.sort_by(|a, b| a.name.cmp(&b.name));
        for profile in names {
            let _ = writeln!(out, "\n[profiles.{}]", key(&profile.name));
            if let Some(ssh) = &profile.ssh {
                if !profile.icon.is_empty() {
                    let _ = writeln!(out, "icon = {}", text(&profile.icon));
                }
                if let Some(colour) = profile.colour {
                    let _ = writeln!(out, "colour = {}", text(&colour.to_hex()));
                }
                write_look(&mut out, &profile.look);
                let _ = writeln!(out, "\n[profiles.{}.ssh]", key(&profile.name));
                let _ = writeln!(out, "host = {}", text(&ssh.host));
                if !ssh.user.is_empty() {
                    let _ = writeln!(out, "user = {}", text(&ssh.user));
                }
                let _ = writeln!(out, "port = {}", ssh.port);
                if let Some(key) = &ssh.key {
                    let _ = writeln!(out, "key = {}", text(key));
                }
                if !ssh.hops.is_empty() {
                    write_string_list(&mut out, "hops", ssh.hops.iter().map(String::as_str));
                }
                if let Some(password) = &ssh.password {
                    let _ = writeln!(out, "password = {}", text(password));
                }
            } else {
                let _ = writeln!(out, "command = {}", text(&profile.command));
                if !profile.icon.is_empty() {
                    let _ = writeln!(out, "icon = {}", text(&profile.icon));
                }
                if let Some(colour) = profile.colour {
                    let _ = writeln!(out, "colour = {}", text(&colour.to_hex()));
                }
                write_look(&mut out, &profile.look);
            }
        }
        let mut snippet_names: Vec<&Snippet> = self.snippets.iter().collect();
        snippet_names.sort_by(|a, b| a.name.cmp(&b.name));
        for snippet in snippet_names {
            let _ = writeln!(out, "\n[snippets.{}]", key(&snippet.name));
            let _ = writeln!(out, "text = {}", text(&snippet.text));
            if !snippet.pins.is_empty() {
                write_string_list(
                    &mut out,
                    "profiles",
                    snippet.pins.iter().map(String::as_str),
                );
            }
            if let Some(chord) = &snippet.key {
                let _ = writeln!(out, "key = {}", text(chord));
            }
        }
        out.push_str("\n[ui]\n");
        let _ = writeln!(out, "logo = {}", self.logo);
        let _ = writeln!(out, "tab_numbers = {}", self.tab_numbers);
        let _ = writeln!(out, "status_bar = {}", self.status_bar);
        let _ = writeln!(out, "close_profile_tabs = {}", self.close_profile_tabs);
        let _ = writeln!(out, "restore_session = {}", self.restore_session);
        let _ = writeln!(out, "link_key = {}", text(&self.link_key));
        write_string_list(
            &mut out,
            "recent_profiles",
            self.recent_profiles.iter().map(String::as_str),
        );
        let _ = writeln!(out, "sidebar = {}", self.sidebar);
        let _ = writeln!(out, "sidebar_side = {}", text(self.sidebar_side.name()));
        let _ = writeln!(out, "onboarding = {}", self.onboarding);
        out.push_str("\n[keys]\n");
        for action in Action::ALL {
            let _ = writeln!(out, "{} = {}", action.name(), text(self.keys.chord(action)));
        }
        out.push_str("\n[status]\n");
        let _ = writeln!(out, "cpu = {}", self.status.cpu);
        let _ = writeln!(out, "memory = {}", self.status.memory);
        let _ = writeln!(out, "disk = {}", self.status.disk);
        let _ = writeln!(out, "network = {}", self.status.network);
        let _ = writeln!(out, "progress = {}", self.status.progress);
        let _ = writeln!(out, "style = {}", text(self.status_style.name()));
        write_string_list(
            &mut out,
            "disk_mounts",
            self.disk_mounts.iter().map(String::as_str),
        );
        out
    }

    /// Writes this config over `path`, creating its directory. The settings panel and the
    /// profiles rail call it after every change, so the file and the window agree.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
        }
        std::fs::write(path, self.to_toml())
            .map_err(|err| format!("cannot write {}: {err}", path.display()))
    }

    /// Writes `assets/config.toml` to `path`, creating the directory.
    pub fn write_default(path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|err| format!("cannot create {}: {err}", dir.display()))?;
        }
        std::fs::write(path, DEFAULT_TOML)
            .map_err(|err| format!("cannot write {}: {err}", path.display()))
    }
}

/// Whether two snippets would both apply to a profile: an empty pin list means every
/// terminal, so it overlaps every other list; two non-empty lists overlap when they name
/// the same profile.
pub fn share_pins(a: &[String], b: &[String]) -> bool {
    a.is_empty() || b.is_empty() || a.iter().any(|pin| b.contains(pin))
}

/// Why a snippet cannot take `key`: a window action or an overlapping snippet already
/// holds it. `None` means the key is free. The words name the holder, never a path.
pub fn snippet_key_conflict(
    keys: &crate::keys::Keys,
    snippets: &[Snippet],
    editing: Option<usize>,
    pins: &[String],
    key: &str,
) -> Option<String> {
    let text = crate::keys::Chord::parse(key)?.text();
    if let Some(action) = keys.action(&text) {
        return Some(format!("{text} is already {}", action.label()));
    }
    snippets
        .iter()
        .enumerate()
        .find(|(index, snippet)| {
            Some(*index) != editing
                && snippet
                    .key
                    .as_deref()
                    .is_some_and(|held| crate::keys::Chord::same(held, &text))
                && share_pins(pins, &snippet.pins)
        })
        .map(|(_, snippet)| format!("{text} is already {}", snippet.name))
}

/// A non-empty trimmed string from the file, or `None` when it is absent or blank.
fn clean(value: Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// Writes a profile's look overrides into its table, only the fields it sets.
fn write_look(out: &mut String, look: &Overrides) {
    if let Some(theme) = &look.theme {
        out.push_str(&format!("theme = {}\n", text(theme)));
    }
    if let Some(family) = &look.font_family {
        out.push_str(&format!("font_family = {}\n", text(family)));
    }
    if let Some(size) = look.font_size {
        out.push_str(&format!("font_size = {size}\n"));
    }
    if let Some(weight) = look.font_weight {
        out.push_str(&format!("font_weight = {weight}\n"));
    }
    if let Some(family) = &look.font_bold_family {
        out.push_str(&format!("font_bold_family = {}\n", text(family)));
    }
    if let Some(weight) = look.font_bold_weight {
        out.push_str(&format!("font_bold_weight = {weight}\n"));
    }
}

/// A TOML string: the quotes, and the two characters a basic string escapes.
fn text(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Writes `name = ["one", "two"]` with the file's string quoting, without a temporary Vec.
fn write_string_list(
    out: &mut String,
    name: &str,
    items: impl IntoIterator<Item = impl AsRef<str>>,
) {
    use std::fmt::Write as _;

    let _ = write!(out, "{name} = [");
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        out.push_str(&text(item.as_ref()));
    }
    out.push_str("]\n");
}

/// A profile's name as a table key: bare when the letters allow it, quoted otherwise.
fn key(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if bare {
        name.to_string()
    } else {
        text(name)
    }
}

/// The files to watch for a live reload: the config, and the theme file when the
/// theme is a path rather than a built-in name.
pub fn watch_paths(path: &Path, config: &Config) -> Vec<PathBuf> {
    let mut paths = vec![path.to_path_buf()];
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    if !Theme::names().contains(&config.theme_name.as_str()) {
        paths.push(dir.join(&config.theme_name));
    }
    // A profile may name a theme file of its own; its edits reload the window too.
    for profile in &config.profiles {
        if let Some(theme) = &profile.look.theme {
            if !Theme::names().contains(&theme.as_str()) {
                let profile_theme = dir.join(theme);
                if !paths.contains(&profile_theme) {
                    paths.push(profile_theme);
                }
            }
        }
    }
    paths
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    theme: Option<String>,
    font_family: Option<String>,
    font_size: Option<f32>,
    font_weight: Option<u16>,
    font_bold_family: Option<String>,
    font_bold_weight: Option<u16>,
    cursor_style: Option<String>,
    cursor_blink: Option<bool>,
    margin: Option<u32>,
    export_dir: Option<String>,
    scrollback: Option<usize>,
    /// A name and the command it starts, per profile, or a table with the tile's own
    /// icon and colour.
    #[serde(default)]
    profiles: std::collections::BTreeMap<String, RawProfile>,
    /// A name and its saved command, per snippet.
    #[serde(default)]
    snippets: std::collections::BTreeMap<String, RawSnippet>,
    language: Option<String>,
    #[serde(default)]
    ui: RawUi,
    #[serde(default)]
    keys: RawKeys,
    #[serde(default)]
    status: RawStatus,
}

/// The `[keys]` table: one chord per action, named as [`Action::name`] names them.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawKeys {
    new_tab: Option<String>,
    close_pane: Option<String>,
    split_horizontal: Option<String>,
    split_vertical: Option<String>,
    focus_left: Option<String>,
    focus_right: Option<String>,
    focus_up: Option<String>,
    focus_down: Option<String>,
    copy: Option<String>,
    paste: Option<String>,
    sidebar: Option<String>,
    /// The old name of the sidebar chord. It still sets the same action.
    sidebar_mode: Option<String>,
    settings: Option<String>,
    palette: Option<String>,
    snippet_group: Option<String>,
}

impl RawKeys {
    /// Each action with the chord the table names for it, if it names one.
    fn pairs(&self) -> [(Action, Option<&str>); 14] {
        [
            (Action::NewTab, self.new_tab.as_deref()),
            (Action::ClosePane, self.close_pane.as_deref()),
            (Action::SplitHorizontal, self.split_horizontal.as_deref()),
            (Action::SplitVertical, self.split_vertical.as_deref()),
            (Action::FocusLeft, self.focus_left.as_deref()),
            (Action::FocusRight, self.focus_right.as_deref()),
            (Action::FocusUp, self.focus_up.as_deref()),
            (Action::FocusDown, self.focus_down.as_deref()),
            (Action::Copy, self.copy.as_deref()),
            (Action::Paste, self.paste.as_deref()),
            (
                Action::Sidebar,
                self.sidebar.as_deref().or(self.sidebar_mode.as_deref()),
            ),
            (Action::Settings, self.settings.as_deref()),
            (Action::Palette, self.palette.as_deref()),
            (Action::SnippetGroup, self.snippet_group.as_deref()),
        ]
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawUi {
    logo: Option<bool>,
    tab_numbers: Option<bool>,
    status_bar: Option<bool>,
    close_profile_tabs: Option<bool>,
    restore_session: Option<bool>,
    link_key: Option<String>,
    recent_profiles: Option<Vec<String>>,
    sidebar: Option<RawSidebar>,
    /// `right` or `left`: the edge the rail sits on.
    sidebar_side: Option<String>,
    /// The old unfolded width. Read and ignored: one slim rail stays.
    #[allow(dead_code)]
    sidebar_width: Option<f32>,
    onboarding: Option<bool>,
}

/// The sidebar setting: the new on/off switch, or an old mode word kept shown.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawSidebar {
    Shown(bool),
    #[allow(dead_code)]
    Legacy(String),
}

/// A profile as the file writes it: the command alone, or a table that also says how
/// its tile looks.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawProfile {
    Command(String),
    Detail(Box<RawProfileDetail>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProfileDetail {
    command: Option<String>,
    ssh: Option<RawSsh>,
    icon: Option<String>,
    colour: Option<String>,
    theme: Option<String>,
    font_family: Option<String>,
    font_size: Option<f32>,
    font_weight: Option<u16>,
    font_bold_family: Option<String>,
    font_bold_weight: Option<u16>,
}

/// A snippet as the file writes it: the text alone, or a table that also says which
/// profiles it belongs to and which chord runs it.
#[derive(Deserialize)]
#[serde(untagged)]
enum RawSnippet {
    Text(String),
    Detail(RawSnippetDetail),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSnippetDetail {
    text: String,
    #[serde(default)]
    profiles: Vec<String>,
    key: Option<String>,
}

/// An SSH profile as the file writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSsh {
    host: String,
    user: Option<String>,
    port: Option<u16>,
    hops: Option<Vec<String>>,
    key: Option<String>,
    password: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawStatus {
    cpu: Option<bool>,
    memory: Option<bool>,
    disk: Option<bool>,
    network: Option<bool>,
    progress: Option<bool>,
    /// `percent` or `bars`: how the band draws each share.
    style: Option<String>,
    disk_mounts: Option<Vec<String>>,
}
