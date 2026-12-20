//! The words the interface shows, in one place.
//!
//! A string inside a widget cannot be found, listed or translated, so no widget holds
//! one: every character the window shows as itself lives here.

/// The button at the right end of the title bar: a new tab.
pub const NEW_TAB: char = '+';

/// The button on the active tab: close that tab.
pub const CLOSE_TAB: char = '×';
/// The button at the top right of a popup: close it without saving.
pub const POPUP_CLOSE: &str = "×";

/// Between the tab number and the title, as in `2:shell`.
pub const TAB_NUMBER: char = ':';

/// A tab whose pane has no title of its own.
pub const FALLBACK_TITLE: &str = "shell";

/// What a pane says when the session under it is gone. The words go into the screen, so
/// they last until the next session draws over them.
pub const SESSION_LOST: &str = "[connection lost: press a key to connect again]";
pub const SESSION_ENDED: &str = "[session ended: press a key to connect again]";
pub const SESSION_HOST_KEY_REFUSED: &str =
    "[host key refused: the host key changed; press a key to connect again]";

/// The terminal's menu, which a right press on the grid opens.
pub const MENU_COPY: &str = "Copy";
pub const MENU_PASTE: &str = "Paste";
pub const MENU_COPY_PATH: &str = "Copy current path";
pub const MENU_EXPORT: &str = "Export to file";
/// The snackbar after "Export to file" finishes.
pub const EXPORT_WROTE: &str = "Exported to";
pub const EXPORT_FAILED: &str = "Export failed:";
/// The other snackbar messages after a change or a failed write.
pub const PROFILE_SAVED: &str = "Profile saved";
pub const PROFILE_DELETED: &str = "Profile deleted";
pub const SNIPPET_SAVED: &str = "Snippet saved";
pub const SNIPPET_DELETED: &str = "Snippet deleted";
pub const PROFILE_IMPORTED_ONE: &str = "profile imported";
pub const PROFILES_IMPORTED: &str = "profiles imported";
pub const CONFIG_SAVE_FAILED: &str = "Could not save the config:";
pub const MENU_NEW_TERMINAL: &str = "New terminal";
pub const MENU_NEW_PROFILE: &str = "New terminal with profile";
pub const MENU_CLOSE_TERMINAL: &str = "Close current terminal";
pub const MENU_SPLIT: &str = "Split";
pub const MENU_SPLIT_RIGHT: &str = "Right";
pub const MENU_SPLIT_LEFT: &str = "Left";
pub const MENU_SPLIT_UP: &str = "Up";
pub const MENU_SPLIT_DOWN: &str = "Down";

/// The tile under the profiles, which opens the new profile popup.
pub const SIDEBAR_NEW_PROFILE: &str = "New profile";

/// The two tiles at the bottom of the rail: the snippets, and the settings.
pub const SIDEBAR_SNIPPETS: &str = "Snippets";
pub const SIDEBAR_SETTINGS: &str = "Settings";

/// The sidebar's snippet list, and the popup that makes one.
pub const SNIPPETS_GLOBAL: &str = "All terminals";
pub const SNIPPETS_NONE: &str = "Nothing here yet.";
pub const SNIPPETS_NEW: &str = "+ New snippet";
pub const SNIPPET_NEW: &str = "New snippet";
pub const SNIPPET_EDIT: &str = "Edit snippet";
pub const SNIPPET_FORM_NAME: &str = "Name";
pub const SNIPPET_FORM_TEXT: &str = "Text it types";
pub const SNIPPET_FORM_PROFILES: &str = "Profiles";
pub const SNIPPET_FORM_ANY: &str = "No profile chosen: it runs in every terminal.";
pub const SNIPPET_GONE: &str = "gone";
pub const SNIPPET_NO_TEXT: &str = "A snippet needs a name and some text.";
pub const SNIPPET_NAME_TAKEN: &str = "Another snippet already has this name.";
pub const SNIPPET_KEY_TAKEN: &str = "Another snippet with an overlapping profile uses this key.";
pub const SNIPPET_KEY: &str = "Key";
pub const SNIPPET_NO_KEY: &str = "No key";
pub const SNIPPETS_EDIT: &str = "Edit";
pub const SNIPPETS_NOTE: &str =
    "A snippet's key types it into the focused pane, as a press on its row does.";
pub const SNIPPET_GROUP_TITLE: &str = "Run snippet";
pub const SNIPPET_GROUP_NONE: &str = "No snippets for this profile.";

/// A profile's menu, which a right press on its tile opens.
pub const PROFILE_EDIT: &str = "Edit profile";
pub const PROFILE_DELETE: &str = "Delete profile";

/// The new profile popup, and the one that edits a profile.
pub const PROFILE_NEW: &str = "New profile";
pub const PROFILE_FORM_CONNECTION: &str = "Connection";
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
pub const PROFILE_VALUE: &str = "Brightness";
pub const PROFILE_FORM_CREDENTIALS: &str = "Host credentials";
pub const PROFILE_FORM_KEY: &str = "Identity file (left empty, ssh uses its own)";
pub const PROFILE_FORM_PASSWORD: &str = "Password (saved in the system keyring)";
pub const PROFILE_FORM_PASSWORD_HINT: &str = "Type a password to save it in the keyring";
pub const PROFILE_FORM_PASSWORD_SAVED: &str = "Saved in the keyring; type a new one to replace it";
pub const PROFILE_FORM_PASSWORD_PENDING: &str =
    "Saved password will be removed on Save; type a new one to replace it";
pub const PROFILE_FORM_CREDENTIALS_PENDING: &str = "Host credentials (will be removed on Save)";
pub const PROFILE_FORM_FORGET: &str = "Forget";
pub const PROFILE_FORM_LOOK: &str = "Look overrides (empty inherits the global setting)";
pub const PROFILE_FORM_THEME: &str = "Theme";
pub const PROFILE_FORM_FONT: &str = "Font family";
pub const PROFILE_FORM_FONT_SIZE: &str = "Font size (6 to 48)";
pub const PROFILE_FORM_INHERIT: &str = "Use global";
pub const PROFILE_FORM_KEY_HINT: &str = "No file chosen";
pub const PROFILE_PICK_FILE: &str = "Choose a file";
pub const PROFILE_KEY_CLEAR: &str = "Clear";
pub const PROFILE_FOLDER_UP: &str = "Up";
pub const PROFILE_NAME_TAKEN: &str = "Another profile already has this name.";
pub const PROFILE_IMPORT_SSH: &str = "Import from ~/.ssh/config";
pub const PROFILE_IMPORT_HIDE: &str = "Hide the list";
pub const PROFILE_IMPORT_NONE: &str = "The file names no host.";
pub const PROFILE_IMPORT_ALL: &str = "Import all";
pub const PROFILE_LEGACY_COMMAND: &str =
    "This is an older command profile. Convert it to a snippet to keep its command.";
pub const PROFILE_MIGRATE: &str = "Convert to snippet";
pub const PROFILE_CREATE: &str = "Create";
pub const PROFILE_SAVE: &str = "Save";
pub const PROFILE_CANCEL: &str = "Cancel";
pub const PROFILE_NO_NAME: &str = "A profile needs a name and something to start.";
pub const PROFILE_NO_HOST: &str = "An SSH profile needs a host.";
pub const PROFILE_BAD_PORT: &str = "The port must be a number from 1 to 65535.";
pub const PROFILE_BAD_FONT_SIZE: &str = "The font size must be a number from 6 to 48.";

/// The settings panel at the bottom-right of the window.
pub const SETTINGS_TITLE: &str = "Settings";
pub const SETTINGS_APPEARANCE: &str = "Appearance";
pub const SETTINGS_TERMINAL: &str = "Terminal";
pub const SETTINGS_WINDOW: &str = "Window";
pub const SETTINGS_STATUS_SECTION: &str = "Status bar";
pub const SETTINGS_STATUS_SHOWS: &str = "Items to show";
pub const SETTINGS_STATUS_STYLE: &str = "Numbers shown as";
pub const SETTINGS_SEARCH_HINT: &str = "Search settings";
pub const SETTINGS_SEARCH_NONE: &str = "No setting matches.";
pub const SETTINGS_STATUS_PERCENT: &str = "Percents";
pub const SETTINGS_STATUS_BARS: &str = "Bars";
pub const SETTINGS_THEME: &str = "Theme";
pub const SETTINGS_FONT: &str = "Terminal font";
pub const SETTINGS_FONT_SIZE: &str = "Font size";
pub const SETTINGS_FONT_WEIGHT: &str = "Normal text weight";
pub const SETTINGS_BOLD_WEIGHT: &str = "Bold text weight";
pub const SETTINGS_SCROLLBACK: &str = "Scrollback lines";
pub const SETTINGS_EXPORT_DIR: &str = "Export folder";
pub const SETTINGS_EXPORT_HINT: &str = "Default: beside the program";
pub const SETTINGS_EXPORT_CHOOSE: &str = "Choose…";
pub const SETTINGS_EXPORT_CLEAR: &str = "Reset";
pub const SETTINGS_CURSOR_SHAPE: &str = "Cursor shape";
pub const SETTINGS_CURSOR_BLINK: &str = "Blinking cursor";
pub const SETTINGS_LINK_KEY: &str = "Open links with";
pub const SETTINGS_LINK_NONE: &str = "No key";
pub const SETTINGS_MARGIN: &str = "Space around the terminal";
pub const SETTINGS_STATUS_BAR: &str = "Show status bar";
pub const SETTINGS_CLOSE_PROFILE_TABS: &str = "Close profile tab when it ends";
pub const SETTINGS_LOGO: &str = "Show logo";
pub const SETTINGS_TAB_NUMBERS: &str = "Show tab numbers";
pub const SETTINGS_RESTORE_SESSION: &str = "Restore tabs and sessions";
pub const SETTINGS_ONBOARDING: &str = "Walkthrough";
pub const SETTINGS_ONBOARDING_AGAIN: &str = "Open walkthrough";
pub const SETTINGS_LANGUAGE: &str = "Language";
pub const LANGUAGE_ENGLISH: &str = "English";

/// The walkthrough: the card, its topics, steps and keys.
pub const ONBOARDING_TITLE: &str = "Walkthrough";
pub const ONBOARDING_PROFILES_TITLE: &str = "Profiles";
pub const ONBOARDING_TABS_TITLE: &str = "Tabs and panes";
pub const ONBOARDING_SNIPPETS_TITLE: &str = "Snippets";
pub const ONBOARDING_SETTINGS_TITLE: &str = "Settings and themes";
pub const ONBOARDING_TERMINAL_TITLE: &str = "The terminal";
pub const ONBOARDING_STEP_OPEN_PROFILE_TITLE: &str = "Open a profile";
pub const ONBOARDING_STEP_OPEN_PROFILE_TEXT: &str =
    "Hover a demo tile to see its name slide out. Press a tile to open its demo tab. Right-click a tile to edit or delete it.";
pub const ONBOARDING_STEP_NEW_PROFILE_TITLE: &str = "Add a profile";
pub const ONBOARDING_STEP_NEW_PROFILE_TEXT: &str =
    "Use + at the foot of the rail to open the new-profile form. A custom profile runs a local command; an SSH profile connects to a host.";
pub const ONBOARDING_STEP_TABS_TITLE: &str = "Open, pick and move tabs";
pub const ONBOARDING_STEP_TABS_TEXT: &str =
    "Press + at the end of the tab bar to open a tab. Press a tab to pick it, press its × to close it, and drag a tab to a new place.";
pub const ONBOARDING_STEP_TAB_MENU_TITLE: &str = "Tab menu and split panes";
pub const ONBOARDING_STEP_TAB_MENU_TEXT: &str =
    "Right-click a tab to rename, pin or duplicate it. Split the focused pane from the terminal menu or with the split chords.";
pub const ONBOARDING_STEP_SNIPPET_LIST_TITLE: &str = "The list and its two groups";
pub const ONBOARDING_STEP_SNIPPET_LIST_TEXT: &str =
    "The snippets tile opens the list. The top group holds the snippets pinned to the profile of the focused tab; they show only while that profile is active. The bottom group holds the global snippets; they show in every profile.";
pub const ONBOARDING_STEP_SNIPPET_RUN_TITLE: &str = "Type or run";
pub const ONBOARDING_STEP_SNIPPET_RUN_TEXT: &str =
    "A press on a row types the snippet's text into the focused pane, without Enter. A Ctrl press also presses Enter, so the line runs. The snippet's own key does the same as a plain press.";
pub const ONBOARDING_STEP_SNIPPET_MAKE_TITLE: &str = "Make a snippet";
pub const ONBOARDING_STEP_SNIPPET_MAKE_TEXT: &str =
    "Name: unique. A taken name refuses Save.\nText: what the snippet types. Empty text refuses Save.\nProfiles: choose none to run in every terminal, or one or more to pin it to those profiles. A pin whose profile is gone shows (gone) until you press it off.\nKey (optional): press the key button, then the next chord; Clear removes it. A chord the window answers is refused with that action's name. A chord another snippet holds is allowed only when the profile lists do not overlap; Save is off while the key conflicts.\nSave or Create saves the snippet. Delete in the edit form removes it. Cancel, × and Escape close the form without saving.";
pub const ONBOARDING_STEP_SNIPPET_FIND_TITLE: &str = "Find and manage";
pub const ONBOARDING_STEP_SNIPPET_FIND_TEXT: &str =
    "The snippet group palette (Ctrl+Shift+Space) lists the snippets that run in the active profile, searches by name or text, and runs the chosen row on Enter or a press. It does not edit. Settings → Snippets lists every snippet, including ones pinned only to other profiles, with Edit, Delete and + New snippet. A right press on a list row opens the same edit form.";
pub const ONBOARDING_STEP_SETTINGS_TITLE: &str = "Settings and themes";
pub const ONBOARDING_STEP_SETTINGS_TEXT: &str =
    "Open Settings from the settings tile, the settings button or Ctrl+Shift+S. Pick another theme and watch the window change. Turn the status bar off and on.";
pub const ONBOARDING_STEP_TERMINAL_TITLE: &str = "The terminal";
pub const ONBOARDING_STEP_TERMINAL_TEXT: &str =
    "Scroll the demo scrollback with the wheel, Shift+PageUp, Shift+PageDown and Shift+End. Copy and paste with the chords or the right-press menu.";
pub const ONBOARDING_KEYS: &str = "Keys";
pub fn onboarding_step_of(step: usize, total: usize) -> String {
    format!("Step {} of {}", step + 1, total)
}
/// The keys the walkthrough lists under a page, with what each one does.
pub const ONBOARDING_KEY_NEW_TAB: &str = "New tab";
pub const ONBOARDING_KEY_SPLIT_SIDE: &str = "Split side by side";
pub const ONBOARDING_KEY_SPLIT_STACKED: &str = "Split stacked";
pub const ONBOARDING_KEY_FOCUS: &str = "Move between panes";
pub const ONBOARDING_KEY_CLOSE_PANE: &str = "Close pane";
pub const ONBOARDING_KEY_SNIPPETS: &str = "Open the snippet group";
pub const ONBOARDING_KEY_SETTINGS: &str = "Open Settings";
pub const ONBOARDING_KEY_PALETTE: &str = "Command palette";
pub const ONBOARDING_KEY_COPY: &str = "Copy";
pub const ONBOARDING_KEY_PASTE: &str = "Paste";
pub const ONBOARDING_KEY_NEXT_TAB: &str = "Next tab";
pub const ONBOARDING_CHORD_NEW_TAB: &str = "Ctrl+Shift+T";
pub const ONBOARDING_CHORD_SPLIT_SIDE: &str = "Ctrl+Shift+D";
pub const ONBOARDING_CHORD_SPLIT_STACKED: &str = "Ctrl+Shift+E";
pub const ONBOARDING_CHORD_FOCUS: &str = "Ctrl+Shift+Alt+Arrow";
pub const ONBOARDING_CHORD_CLOSE_PANE: &str = "Ctrl+Shift+W";
pub const ONBOARDING_CHORD_SNIPPETS: &str = "Ctrl+Shift+Space";
pub const ONBOARDING_CHORD_SETTINGS: &str = "Ctrl+Shift+S";
pub const ONBOARDING_CHORD_PALETTE: &str = "Ctrl+Shift+P";
pub const ONBOARDING_CHORD_COPY: &str = "Ctrl+Shift+C";
pub const ONBOARDING_CHORD_PASTE: &str = "Ctrl+Shift+V";
pub const ONBOARDING_CHORD_NEXT_TAB: &str = "Ctrl+Tab";
pub const ONBOARDING_BACK: &str = "Back";
pub const ONBOARDING_NEXT: &str = "Next";
pub const ONBOARDING_FINISH: &str = "Finish";
/// The line under the card and its Done mark.
pub const ONBOARDING_DEMO_NOTE: &str =
    "Walkthrough mode. Your own tabs and settings return when it closes.";
pub const ONBOARDING_DONE: &str = "Done";
/// Sample words and lines for the built-in demo config.
pub const ONBOARDING_DEMO_SHELL: &str = "shell";
pub const ONBOARDING_DEMO_LOGS: &str = "logs";
pub const ONBOARDING_DEMO_BOX: &str = "box";
pub const ONBOARDING_DEMO_SNIPPET_STATUS: &str = "status";
pub const ONBOARDING_DEMO_SNIPPET_STATUS_TEXT: &str = "echo \"status: demo ok\"";
pub const ONBOARDING_DEMO_SNIPPET_LOGS: &str = "logs";
pub const ONBOARDING_DEMO_SNIPPET_LOGS_TEXT: &str = "echo \"logs: demo ok\"";
pub const ONBOARDING_DEMO_SNIPPET_WHERE: &str = "where";
pub const ONBOARDING_DEMO_SNIPPET_WHERE_TEXT: &str = "echo \"where: demo ok\"";
pub const ONBOARDING_DEMO_SNIPPET_HOST: &str = "host";
pub const ONBOARDING_DEMO_SNIPPET_HOST_TEXT: &str = "echo \"host: demo ok\"";
pub const ONBOARDING_DEMO_KEY_GLOBAL: &str = "Ctrl+Alt+G";
pub const ONBOARDING_DEMO_KEY_PINNED: &str = "Ctrl+Alt+L";
pub const ONBOARDING_DEMO_TERMINAL_TITLE: &str = "TryBit walkthrough demo terminal";
pub const ONBOARDING_DEMO_TERMINAL_HINT: &str =
    "Snippets on the right rail type a harmless echo command.";

/// The command palette: one search list over every window action.
pub const PALETTE_TITLE: &str = "Search actions";
pub const PALETTE_NONE: &str = "No action matches.";
pub const PALETTE_NEXT_TAB: &str = "Next tab";
pub const PALETTE_SPLIT_RIGHT: &str = "Split pane right";
pub const PALETTE_SPLIT_LEFT: &str = "Split pane left";
pub const PALETTE_SPLIT_UP: &str = "Split pane up";
pub const PALETTE_SPLIT_DOWN: &str = "Split pane down";
pub const PALETTE_COPY_PATH: &str = "Copy current path";
pub const PALETTE_EXPORT: &str = "Export to file";
/// The chords the palette shows for the keys that are not rows of `[keys]`.
pub const PALETTE_CHORD_NEXT_TAB: &str = "Ctrl+Tab";
pub const PALETTE_CHORD_RESIZE_LEFT: &str = "Ctrl+Shift+Left";
pub const PALETTE_CHORD_RESIZE_RIGHT: &str = "Ctrl+Shift+Right";
pub const PALETTE_CHORD_SCROLL_BACK: &str = "Shift+PageUp";
pub const PALETTE_CHORD_SCROLL_FORWARD: &str = "Shift+PageDown";
pub const PALETTE_CHORD_SCROLL_BOTTOM: &str = "Shift+End";
pub const PALETTE_PREVIOUS_TAB: &str = "Previous tab";
pub const PALETTE_TAB: &str = "Go to tab";
pub const PALETTE_CLOSE_TAB: &str = "Close tab";
pub const PALETTE_RESIZE_LEFT: &str = "Shrink pane";
pub const PALETTE_RESIZE_RIGHT: &str = "Grow pane";
pub const PALETTE_SCROLL_BACK: &str = "Scroll back a page";
pub const PALETTE_SCROLL_FORWARD: &str = "Scroll forward a page";
pub const PALETTE_SCROLL_BOTTOM: &str = "Scroll to newest line";
pub const PALETTE_OPEN_PROFILE: &str = "Open profile";
pub const PALETTE_EDIT_PROFILE: &str = "Edit profile";
pub const PALETTE_DELETE_PROFILE: &str = "Delete profile";
pub const PALETTE_RUN_SNIPPET: &str = "Run snippet";
pub const PALETTE_THEME: &str = "Theme";

/// The Keybinds group: one row per action, with the chord that runs it.
pub const SETTINGS_KEYS: &str = "Keybinds";
pub const SETTINGS_SNIPPETS: &str = "Snippets";
pub const KEYS_NEW_TAB: &str = "New tab";
pub const KEYS_CLOSE_PANE: &str = "Close pane";
pub const KEYS_SPLIT_HORIZONTAL: &str = "Split side by side";
pub const KEYS_SPLIT_VERTICAL: &str = "Split stacked";
pub const KEYS_FOCUS_LEFT: &str = "Focus pane left";
pub const KEYS_FOCUS_RIGHT: &str = "Focus pane right";
pub const KEYS_FOCUS_UP: &str = "Focus pane up";
pub const KEYS_FOCUS_DOWN: &str = "Focus pane down";
pub const KEYS_COPY: &str = "Copy";
pub const KEYS_PASTE: &str = "Paste";
pub const KEYS_SIDEBAR: &str = "Sidebar";
pub const KEYS_SETTINGS: &str = "Settings panel";
pub const KEYS_PALETTE: &str = "Command palette";
pub const KEYS_SNIPPET_GROUP: &str = "Snippet group";
pub const SETTINGS_KEYS_PRESS: &str = "Press a chord…";
pub const SETTINGS_KEYS_NOTE: &str =
    "Press a chord to listen for the next key. Escape keeps the chord that was there.";
pub const SETTINGS_CPU: &str = "Processor";
pub const SETTINGS_MEMORY: &str = "Memory";
pub const SETTINGS_DISK: &str = "Disks";
pub const SETTINGS_DISK_MOUNTS: &str = "Mount points";
pub const SETTINGS_DISK_MOUNTS_HINT: &str = "Separate with commas";
pub const SETTINGS_NETWORK: &str = "Network";
pub const SETTINGS_PROGRESS: &str = "Progress";
pub const SETTINGS_CLOSE: &str = "Close";

/// The button that takes a snippet away.
pub const SNIPPET_DELETE: &str = "Delete";
/// The two buttons that step a setting back and forward.
pub const SETTINGS_BACK: &str = "‹";
pub const SETTINGS_FORWARD: &str = "›";
/// What a snippet's one-line text ends with when it was cut to fit its row.
pub const SETTINGS_CUT: &str = "…";

/// The title bar's menu, which a right press on the bar opens.
pub const MENU_NEW_TAB: &str = "New tab";
pub const MENU_MINIMIZE: &str = "Minimize";
pub const MENU_MAXIMIZE: &str = "Maximize";
pub const MENU_CLOSE: &str = "Close";

/// A tab's own menu, which a right press on the tab opens.
pub const TAB_RENAME: &str = "Rename tab";
pub const TAB_PIN: &str = "Pin tab";
pub const TAB_UNPIN: &str = "Unpin tab";
pub const TAB_DUPLICATE: &str = "Duplicate tab";
pub const TAB_RENAME_PROMPT: &str = "Tab name";
pub const TAB_RENAME_HINT: &str = "Leave empty for the default name";
pub const TAB_SAVE: &str = "Save";
pub const TAB_CANCEL: &str = "Cancel";

/// The startup notice for a session file that could not be restored.
pub const SESSION_BROKEN_TITLE: &str = "Session restore failed";
pub const SESSION_BROKEN_INFO: &str =
    "The session file could not be restored, so the window opened fresh.";
pub const SESSION_BROKEN_KEEP_HINT: &str =
    "Keep leaves the file untouched and stops this run from saving over it.";
pub const SESSION_BROKEN_DELETE: &str = "Delete session file";
pub const SESSION_BROKEN_KEEP: &str = "Keep file";

/// A byte count's units, smallest first. The status bar's numbers ride beside an icon
/// rather than a word, so the words it shows are this list, the mounts and the rates.
pub const BYTE_UNITS: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
pub const PER_SECOND: &str = "/s";

/// The status bar's word for a view that is not on the newest line, as `12 back`.
pub const SCROLLED_BACK: &str = "back";
