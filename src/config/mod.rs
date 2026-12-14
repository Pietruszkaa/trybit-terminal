//! The configuration file: one TOML file in `~/.config/trybit/terminal/`.
//!
//! Every default is a key in `assets/config.toml`, which is written on first run, so a
//! user can read and change every choice the app makes. A file that does not parse is
//! reported and the last good values stay in force; it never stops the terminal.

pub mod watch;

use std::path::{Path, PathBuf};

use serde::Deserialize;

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
pub const SCROLLBACK: std::ops::RangeInclusive<usize> = 0..=1_000_000;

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
    /// The empty border around the grid, in logical pixels.
    pub margin: u32,
    /// The commands a new terminal can be started with, by name: `[profiles]` in the
    /// config, one entry per profile. Empty when the file names none, and then the
    /// menu starts the same shell as a new terminal.
    pub profiles: Vec<(String, String)>,
    /// The directory "Export to file" writes to. Empty means beside the program.
    pub export_dir: String,
    pub scrollback: usize,
    /// The mounts the status bar measures. One entry is one disk, so `/home` on the
    /// same filesystem as `/` is not a second, identical row unless it is named here.
    pub disk_mounts: Vec<String>,
    /// One off switch for the tab bar; false gives the panes the whole window.
    pub tab_bar: bool,
    /// One off switch for the status bar at the bottom, and one per number it shows.
    pub status_bar: bool,
    pub status: Status,
}

/// What the status bar may show. Every field is a switch, so a slow machine can show
/// only what its owner watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
            theme_name: "trybit-dark".to_string(),
            theme: Theme::default(),
            font_family: crate::font::BUNDLED_FAMILY.to_string(),
            font_size: 14.0,
            font_weight: 400,
            font_bold_family: String::new(),
            font_bold_weight: 700,
            margin: 0,
            profiles: Vec::new(),
            export_dir: String::new(),
            scrollback: 3500,
            disk_mounts: vec!["/".to_string()],
            tab_bar: true,
            status_bar: true,
            status: Status::default(),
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
        let theme_name = raw.theme.unwrap_or(defaults.theme_name);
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
        let mut profiles = Vec::with_capacity(raw.profiles.len());
        for (name, command) in raw.profiles {
            let name = name.trim().to_string();
            let command = command.trim().to_string();
            if name.is_empty() || command.is_empty() {
                return Err(format!(
                    "profiles: '{name}' names no command, so the profile would start nothing"
                ));
            }
            profiles.push((name, command));
        }
        Ok(Self {
            theme_name,
            theme,
            font_family: raw.font_family.unwrap_or(defaults.font_family),
            font_size,
            font_weight,
            font_bold_family: raw.font_bold_family.unwrap_or(defaults.font_bold_family),
            font_bold_weight,
            margin,
            profiles,
            export_dir,
            scrollback,
            disk_mounts,
            tab_bar: raw.ui.tab_bar.unwrap_or(defaults.tab_bar),
            status_bar: raw.ui.status_bar.unwrap_or(defaults.status_bar),
            status: Status {
                cpu: raw.status.cpu.unwrap_or(defaults.status.cpu),
                memory: raw.status.memory.unwrap_or(defaults.status.memory),
                disk: raw.status.disk.unwrap_or(defaults.status.disk),
                network: raw.status.network.unwrap_or(defaults.status.network),
                progress: raw.status.progress.unwrap_or(defaults.status.progress),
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
                Ok(()) => (
                    Config::default(),
                    Some(format!("no config yet, wrote {}", path.display())),
                ),
                Err(write) => (Config::default(), Some(format!("{err}; and {write}"))),
            },
            Err(err) => (Config::default(), Some(err)),
        }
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

/// The files to watch for a live reload: the config, and the theme file when the
/// theme is a path rather than a built-in name.
pub fn watch_paths(path: &Path, config: &Config) -> Vec<PathBuf> {
    let mut paths = vec![path.to_path_buf()];
    if !Theme::names().contains(&config.theme_name.as_str()) {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        paths.push(dir.join(&config.theme_name));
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
    margin: Option<u32>,
    export_dir: Option<String>,
    scrollback: Option<usize>,
    /// A name and the command it starts, per profile.
    #[serde(default)]
    profiles: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    ui: RawUi,
    #[serde(default)]
    status: RawStatus,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawUi {
    tab_bar: Option<bool>,
    status_bar: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct RawStatus {
    cpu: Option<bool>,
    memory: Option<bool>,
    disk: Option<bool>,
    network: Option<bool>,
    progress: Option<bool>,
    disk_mounts: Option<Vec<String>>,
}
