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

/// The tile under the profiles, which opens the new profile popup.
pub const SIDEBAR_NEW_PROFILE: &str = "New profile";

/// The two tiles at the bottom of the rail: the snippets, and the settings.
pub const SIDEBAR_SNIPPETS: &str = "Snippets";
pub const SIDEBAR_SETTINGS: &str = "Settings";

/// A profile's menu, which a right press on its tile opens.
pub const PROFILE_EDIT: &str = "Edit profile";
pub const PROFILE_DELETE: &str = "Delete profile";

/// The new profile popup, and the one that edits a profile.
pub const PROFILE_NEW: &str = "New profile";
pub const PROFILE_FORM_NAME: &str = "Name";
pub const PROFILE_FORM_TYPE: &str = "Type";
pub const PROFILE_TYPE_CUSTOM: &str = "Command";
pub const PROFILE_TYPE_SSH: &str = "SSH";
pub const PROFILE_FORM_COMMAND: &str = "Command";
pub const PROFILE_FORM_HOST: &str = "Host";
pub const PROFILE_FORM_USER: &str = "User";
pub const PROFILE_FORM_PORT: &str = "Port";
pub const PROFILE_FORM_HOPS: &str = "Hops (host or profile name, comma separated)";
pub const PROFILE_FORM_HOPS_HINT: &str = "An SSH profile can jump through another one by name.";
pub const PROFILE_FORM_ICON: &str = "Icon";
pub const PROFILE_CHOOSE_ICON: &str = "Choose an icon";
pub const PROFILE_HIDE_ICONS: &str = "Hide the icons";
pub const PROFILE_FORM_COLOUR: &str = "Tile colour";
pub const PROFILE_CHANNEL_RED: &str = "R";
pub const PROFILE_CHANNEL_GREEN: &str = "G";
pub const PROFILE_CHANNEL_BLUE: &str = "B";
pub const PROFILE_FORM_CREDENTIALS: &str = "Host credentials";
pub const PROFILE_FORM_KEY: &str = "Identity file (left empty, ssh uses its own)";
pub const PROFILE_FORM_KEY_HINT: &str = "No file chosen";
pub const PROFILE_PICK_FILE: &str = "Choose a file";
pub const PROFILE_KEY_CLEAR: &str = "Clear";
pub const PROFILE_FOLDER_UP: &str = "Up";
pub const PROFILE_NAME_TAKEN: &str = "Another profile already has this name.";
pub const PROFILE_IMPORT_SSH: &str = "Import from ~/.ssh/config";
pub const PROFILE_IMPORT_HIDE: &str = "Hide the list";
pub const PROFILE_IMPORT_NONE: &str = "The file names no host.";
pub const PROFILE_CREATE: &str = "Create";
pub const PROFILE_SAVE: &str = "Save";
pub const PROFILE_CANCEL: &str = "Cancel";
pub const PROFILE_NO_NAME: &str = "A profile needs a name and something to start.";
pub const PROFILE_NO_HOST: &str = "An SSH profile needs a host.";
pub const PROFILE_BAD_PORT: &str = "The port must be a number from 1 to 65535.";

/// The settings panel at the bottom-right of the window.
pub const SETTINGS_TITLE: &str = "Settings";
pub const SETTINGS_APPEARANCE: &str = "Look";
pub const SETTINGS_TERMINAL: &str = "Terminal";
pub const SETTINGS_WINDOW: &str = "User interface";
pub const SETTINGS_STATUS_SECTION: &str = "Status bar";
pub const SETTINGS_STATUS_SHOWS: &str = "Show";
pub const SETTINGS_STATUS_STYLE: &str = "Style";
pub const SETTINGS_STATUS_PERCENT: &str = "Percents";
pub const SETTINGS_STATUS_BARS: &str = "Bars";
pub const SETTINGS_THEME: &str = "Theme";
pub const SETTINGS_FONT: &str = "Font";
pub const SETTINGS_FONT_SIZE: &str = "Font size";
pub const SETTINGS_FONT_WEIGHT: &str = "Weight";
pub const SETTINGS_BOLD_WEIGHT: &str = "Bold weight";
pub const SETTINGS_SCROLLBACK: &str = "Scrollback";
pub const SETTINGS_SIDEBAR: &str = "Sidebar";
pub const SETTINGS_TAB_BAR: &str = "Tab bar";
pub const SETTINGS_STATUS_BAR: &str = "Status bar";
pub const SETTINGS_CPU: &str = "Processor";
pub const SETTINGS_MEMORY: &str = "Memory";
pub const SETTINGS_DISK: &str = "Disks";
pub const SETTINGS_NETWORK: &str = "Network";
pub const SETTINGS_PROGRESS: &str = "Progress";
pub const SETTINGS_CLOSE: &str = "Close";
/// The two buttons that step a setting back and forward.
pub const SETTINGS_BACK: &str = "‹";
pub const SETTINGS_FORWARD: &str = "›";

/// The title bar's menu, which a right press on the bar opens.
pub const MENU_NEW_TAB: &str = "New tab";
pub const MENU_MINIMIZE: &str = "Minimize";
pub const MENU_MAXIMIZE: &str = "Maximize";
pub const MENU_CLOSE: &str = "Close";

/// A byte count's units, smallest first. The status bar's numbers ride beside an icon
/// rather than a word, so the words it shows are this list, the mounts and the rates.
pub const BYTE_UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
pub const PER_SECOND: &str = "/s";
