//! The chords the window answers: which action each one runs, and the words the file and
//! the settings panel use for them.
//!
//! A chord is a key and the modifiers held with it, written `Ctrl+Shift+B`. Nothing here
//! knows about winit or egui: the app turns a key press into a chord and asks [`Keys`]
//! which action it runs, so the file, the panel and the window cannot disagree.

use std::collections::BTreeMap;

use crate::ui::strings;

/// One action the window answers with a chord.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    NewTab,
    ClosePane,
    SplitHorizontal,
    SplitVertical,
    FocusLeft,
    FocusRight,
    FocusUp,
    FocusDown,
    Copy,
    Paste,
    SidebarMode,
    Settings,
    Palette,
    SnippetGroup,
}

impl Action {
    /// Every action, in the order the panel lists them.
    pub const ALL: [Action; 14] = [
        Action::NewTab,
        Action::ClosePane,
        Action::SplitHorizontal,
        Action::SplitVertical,
        Action::FocusLeft,
        Action::FocusRight,
        Action::FocusUp,
        Action::FocusDown,
        Action::Copy,
        Action::Paste,
        Action::SidebarMode,
        Action::Settings,
        Action::Palette,
        Action::SnippetGroup,
    ];

    /// The name the file uses, as `[keys] new_tab = "Ctrl+Shift+T"`.
    pub fn name(self) -> &'static str {
        match self {
            Action::NewTab => "new_tab",
            Action::ClosePane => "close_pane",
            Action::SplitHorizontal => "split_horizontal",
            Action::SplitVertical => "split_vertical",
            Action::FocusLeft => "focus_left",
            Action::FocusRight => "focus_right",
            Action::FocusUp => "focus_up",
            Action::FocusDown => "focus_down",
            Action::Copy => "copy",
            Action::Paste => "paste",
            Action::SidebarMode => "sidebar_mode",
            Action::Settings => "settings",
            Action::Palette => "palette",
            Action::SnippetGroup => "snippet_group",
        }
    }

    /// The name a person reads in the panel.
    pub fn label(self) -> &'static str {
        match self {
            Action::NewTab => strings::KEYS_NEW_TAB,
            Action::ClosePane => strings::KEYS_CLOSE_PANE,
            Action::SplitHorizontal => strings::KEYS_SPLIT_HORIZONTAL,
            Action::SplitVertical => strings::KEYS_SPLIT_VERTICAL,
            Action::FocusLeft => strings::KEYS_FOCUS_LEFT,
            Action::FocusRight => strings::KEYS_FOCUS_RIGHT,
            Action::FocusUp => strings::KEYS_FOCUS_UP,
            Action::FocusDown => strings::KEYS_FOCUS_DOWN,
            Action::Copy => strings::KEYS_COPY,
            Action::Paste => strings::KEYS_PASTE,
            Action::SidebarMode => strings::KEYS_SIDEBAR,
            Action::Settings => strings::KEYS_SETTINGS,
            Action::Palette => strings::KEYS_PALETTE,
            Action::SnippetGroup => strings::KEYS_SNIPPET_GROUP,
        }
    }

    /// The chord the action answers until the file or the panel names another.
    pub fn chord(self) -> &'static str {
        match self {
            Action::NewTab => "Ctrl+Shift+T",
            Action::ClosePane => "Ctrl+Shift+W",
            Action::SplitHorizontal => "Ctrl+Shift+D",
            Action::SplitVertical => "Ctrl+Shift+E",
            // Three modifiers and an arrow: no default of a desktop, a window manager,
            // an editor or another terminal claims them.
            Action::FocusLeft => "Ctrl+Shift+Alt+Left",
            Action::FocusRight => "Ctrl+Shift+Alt+Right",
            Action::FocusUp => "Ctrl+Shift+Alt+Up",
            Action::FocusDown => "Ctrl+Shift+Alt+Down",
            Action::Copy => "Ctrl+Shift+C",
            Action::Paste => "Ctrl+Shift+V",
            Action::SidebarMode => "Ctrl+Shift+B",
            Action::Settings => "Ctrl+Shift+S",
            Action::Palette => "Ctrl+Shift+P",
            Action::SnippetGroup => "Ctrl+Shift+Space",
        }
    }
}

/// A key and the modifiers held with it, as `Ctrl+Shift+B`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// The key in the file's words, as `B`, `Enter` or `F5`.
    pub key: String,
}

impl Chord {
    /// Reads a chord from the words the file and the panel use. Answers `None` when the
    /// text is not a chord.
    pub fn parse(text: &str) -> Option<Self> {
        let mut ctrl = false;
        let mut shift = false;
        let mut alt = false;
        let mut key = None;
        for part in text.split('+') {
            let part = part.trim();
            if part.is_empty() {
                return None;
            }
            match part.to_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "shift" => shift = true,
                "alt" | "option" => alt = true,
                _ => {
                    // A chord names one key: a second one is not a chord.
                    if key.is_some() {
                        return None;
                    }
                    key = Some(canonical(part)?);
                }
            }
        }
        Some(Self {
            ctrl,
            shift,
            alt,
            key: key?,
        })
    }

    /// Whether two texts name the same chord, whatever their spelling.
    pub fn same(a: &str, b: &str) -> bool {
        match (Chord::parse(a), Chord::parse(b)) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    }

    /// The words a person reads and the file keeps: `Ctrl+Shift+B`, in one order.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for (held, name) in [
            (self.ctrl, "Ctrl"),
            (self.shift, "Shift"),
            (self.alt, "Alt"),
        ] {
            if held {
                out.push_str(name);
                out.push('+');
            }
        }
        out.push_str(&self.key);
        out
    }
}

/// One key in the words the file and the panel use, or `None` when a chord cannot name it.
fn canonical(key: &str) -> Option<String> {
    const NAMED: [(&str, &str); 18] = [
        ("enter", "Enter"),
        ("return", "Enter"),
        ("tab", "Tab"),
        ("space", "Space"),
        ("escape", "Escape"),
        ("esc", "Escape"),
        ("backspace", "Backspace"),
        ("delete", "Delete"),
        ("insert", "Insert"),
        ("home", "Home"),
        ("end", "End"),
        ("pageup", "PageUp"),
        ("pagedown", "PageDown"),
        ("pgdown", "PageDown"),
        ("up", "Up"),
        ("down", "Down"),
        ("left", "Left"),
        ("right", "Right"),
    ];
    let lower = key.to_lowercase();
    if let Some((_, name)) = NAMED.iter().find(|(word, _)| *word == lower) {
        return Some((*name).to_string());
    }
    if let Some(number) = lower
        .strip_prefix('f')
        .and_then(|rest| rest.parse::<u8>().ok())
    {
        if (1..=12).contains(&number) {
            return Some(format!("F{number}"));
        }
    }
    let mut chars = key.chars();
    let first = chars.next()?;
    if chars.next().is_some() || !first.is_ascii_alphanumeric() {
        return None;
    }
    Some(first.to_ascii_uppercase().to_string())
}

/// Every action's chord, by action. A chord no action holds cannot exist here, so the
/// window never answers a key twice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keys {
    chords: BTreeMap<Action, String>,
}

impl Keys {
    /// The chord an action answers, in the words the file and the panel use.
    pub fn chord(&self, action: Action) -> &str {
        self.chords.get(&action).map(String::as_str).unwrap_or("")
    }

    /// Binds `chord` to `action`, in the words the file and the panel use.
    pub fn set(&mut self, action: Action, chord: String) {
        self.chords.insert(action, chord);
    }

    /// The action whose chord this is, if one has it.
    pub fn action(&self, chord: &str) -> Option<Action> {
        let wanted = Chord::parse(chord)?.text();
        self.chords
            .iter()
            .find(|(_, held)| **held == wanted)
            .map(|(action, _)| *action)
    }

    /// The other action that already answers `chord`, if one does: the reason a chord
    /// cannot be given to `of`.
    pub fn holder(&self, chord: &str, of: Action) -> Option<Action> {
        let wanted = Chord::parse(chord)?.text();
        self.chords
            .iter()
            .find(|(action, held)| **action != of && **held == wanted)
            .map(|(action, _)| *action)
    }
}

impl Default for Keys {
    /// Every action on its own chord, which is what a file that names no key gets.
    fn default() -> Self {
        Self {
            chords: Action::ALL
                .iter()
                .map(|action| (*action, action.chord().to_string()))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_reads_back_as_one_text() {
        let chord = Chord::parse("shift+ctrl+b").expect("a chord");
        assert_eq!(chord.text(), "Ctrl+Shift+B", "one order, one spelling");
        assert_eq!(Chord::parse("Ctrl+Shift+B"), Some(chord));
    }

    #[test]
    fn a_chord_needs_one_key_that_can_be_named() {
        assert!(Chord::parse("Ctrl+Shift").is_none(), "modifiers alone");
        assert!(Chord::parse("Ctrl+Shift+B+Q").is_none(), "two keys");
        assert!(Chord::parse("Hyper+B").is_none(), "an unknown modifier");
        assert_eq!(
            Chord::parse("ctrl+f5").map(|chord| chord.text()),
            Some("Ctrl+F5".to_string())
        );
    }

    #[test]
    fn one_chord_belongs_to_one_action() {
        let default = Keys::default();
        assert_eq!(default.action("Ctrl+Shift+B"), Some(Action::SidebarMode));
        assert_eq!(
            default.holder("ctrl+shift+b", Action::NewTab),
            Some(Action::SidebarMode)
        );
        assert_eq!(default.holder("Ctrl+Shift+B", Action::SidebarMode), None);
        assert_eq!(default.action("Ctrl+Shift+Q"), None, "a free chord");
    }

    #[test]
    fn the_focus_actions_have_their_own_chords() {
        let default = Keys::default();
        assert_eq!(
            default.action("Ctrl+Shift+Alt+Left"),
            Some(Action::FocusLeft)
        );
        assert_eq!(
            default.action("Ctrl+Shift+Alt+Right"),
            Some(Action::FocusRight)
        );
        assert_eq!(default.action("Ctrl+Shift+Alt+Up"), Some(Action::FocusUp));
        assert_eq!(
            default.action("Ctrl+Shift+Alt+Down"),
            Some(Action::FocusDown)
        );
        let mut seen = std::collections::BTreeSet::new();
        for action in Action::ALL {
            assert!(
                seen.insert(default.chord(action).to_string()),
                "{action:?} shares its chord"
            );
        }
    }
}
