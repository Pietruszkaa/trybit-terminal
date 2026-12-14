//! The words the interface shows, in one place.
//!
//! A string inside a widget cannot be found, listed or translated, so no widget holds
//! one: every character the window shows as itself lives here.

/// The button at the right end of the title bar: a new tab.
pub const NEW_TAB: char = '+';

/// The button on the active tab: close that tab.
pub const CLOSE_TAB: char = '×';

/// Between the tab number and the title, as in `2:shell`.
pub const TAB_NUMBER: char = ':';

/// A tab whose pane has no title of its own.
pub const FALLBACK_TITLE: &str = "shell";

/// The three dots of the logo, drawn with the `led1` to `led3` tokens.
pub const LOGO_DOTS: [char; 3] = ['●', '●', '●'];

/// Left of the tab strip, so the dots and the first tab do not touch.
pub const AFTER_LOGO: char = ' ';

/// Fills the bar where no tab is.
pub const BLANK: char = ' ';

/// The terminal's menu, which a right press on the grid opens.
pub const MENU_COPY: &str = "Copy";
pub const MENU_PASTE: &str = "Paste";
pub const MENU_COPY_PATH: &str = "Copy current path";
pub const MENU_EXPORT: &str = "Export to file";
pub const MENU_NEW_TERMINAL: &str = "New terminal";
pub const MENU_NEW_PROFILE: &str = "New terminal with profile";
pub const MENU_CLOSE_TERMINAL: &str = "Close current terminal";

/// The title bar's menu, which a right press on the bar opens.
pub const MENU_NEW_TAB: &str = "New tab";
pub const MENU_MINIMIZE: &str = "Minimize";
pub const MENU_MAXIMIZE: &str = "Maximize";
pub const MENU_CLOSE: &str = "Close";

/// A byte count's units, smallest first. The status bar's numbers ride beside an icon
/// rather than a word, so the words it shows are this list, the mounts and the rates.
pub const BYTE_UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
pub const PER_SECOND: &str = "/s";
