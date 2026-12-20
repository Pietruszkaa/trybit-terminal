//! The walkthrough as plain data: topics, steps, live regions, try actions and done
//! rules. Adding a topic or a step means adding an entry here and its strings; the
//! runner and card never change.

use crate::ui::strings;

/// A part of the window that stays live (usable) on a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Live {
    /// The title bar with its tabs.
    Bar,
    /// The profile rail with its tiles.
    Rail,
    /// The snippets tile, the snippet list and the snippet form while they are open.
    Snippets,
    /// The settings tile or button and the settings panel while it is open.
    Settings,
    /// The terminal grid.
    Terminal,
    /// The snippet group palette while it is open.
    Palette,
    /// Any popup or menu that is open (profile menu and form, tab menu, terminal menu).
    Popup,
}

/// One try action the runner can see. The app and the shell report these as the user
/// works in the live regions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tag {
    ProfileOpened,
    ProfileMenu,
    NewProfile,
    TabOpened,
    TabClosed,
    TabReordered,
    TabPicked,
    TabMenu,
    SplitPanes,
    SnippetsOpened,
    SnippetRun,
    SnippetSaved,
    SnippetPaletteOpened,
    SettingsSnippetsOpened,
    SettingsChanged,
    TerminalScrolled,
    TerminalCopied,
    TerminalPasted,
}

/// When a step shows its `Done` mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Done {
    /// This step has no try action and never shows a mark.
    Never,
    /// Any one of these tags completes the step.
    Any(&'static [Tag]),
    /// Every one of these tags completes the step.
    All(&'static [Tag]),
}

/// The data a demo seed can add. The built-in demo config supplies all of these at
/// once; the field records what a step needs so a new topic can ask for a new seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seed {
    None,
    Profile,
    Snippet,
    Key,
}

/// One card: its words, its live regions, its try action and its optional demo seed.
pub struct Step {
    pub title: &'static str,
    pub body: &'static str,
    pub live: &'static [Live],
    pub done: Done,
    pub seed: Seed,
}

/// A named group of steps and the key rows it shows on the card.
pub struct Topic {
    pub name: &'static str,
    pub steps: &'static [Step],
    pub keys: &'static [(&'static str, &'static str)],
}

/// Every topic, in the order the walkthrough shows them.
pub const TOPICS: &[Topic] = &[
    Topic {
        name: strings::ONBOARDING_PROFILES_TITLE,
        steps: &[
            Step {
                title: strings::ONBOARDING_STEP_OPEN_PROFILE_TITLE,
                body: strings::ONBOARDING_STEP_OPEN_PROFILE_TEXT,
                live: &[Live::Rail, Live::Popup],
                done: Done::Any(&[Tag::ProfileOpened]),
                seed: Seed::Profile,
            },
            Step {
                title: strings::ONBOARDING_STEP_NEW_PROFILE_TITLE,
                body: strings::ONBOARDING_STEP_NEW_PROFILE_TEXT,
                live: &[Live::Rail, Live::Popup],
                done: Done::Any(&[Tag::ProfileMenu, Tag::NewProfile]),
                seed: Seed::Profile,
            },
        ],
        keys: &[(
            strings::ONBOARDING_CHORD_NEW_TAB,
            strings::ONBOARDING_KEY_NEW_TAB,
        )],
    },
    Topic {
        name: strings::ONBOARDING_TABS_TITLE,
        steps: &[
            Step {
                title: strings::ONBOARDING_STEP_TABS_TITLE,
                body: strings::ONBOARDING_STEP_TABS_TEXT,
                live: &[Live::Bar, Live::Popup],
                done: Done::Any(&[
                    Tag::TabOpened,
                    Tag::TabClosed,
                    Tag::TabReordered,
                    Tag::TabPicked,
                ]),
                seed: Seed::None,
            },
            Step {
                title: strings::ONBOARDING_STEP_TAB_MENU_TITLE,
                body: strings::ONBOARDING_STEP_TAB_MENU_TEXT,
                live: &[Live::Bar, Live::Terminal, Live::Popup],
                done: Done::Any(&[Tag::TabMenu, Tag::SplitPanes]),
                seed: Seed::None,
            },
        ],
        keys: &[
            (
                strings::ONBOARDING_CHORD_SPLIT_SIDE,
                strings::ONBOARDING_KEY_SPLIT_SIDE,
            ),
            (
                strings::ONBOARDING_CHORD_SPLIT_STACKED,
                strings::ONBOARDING_KEY_SPLIT_STACKED,
            ),
            (
                strings::ONBOARDING_CHORD_FOCUS,
                strings::ONBOARDING_KEY_FOCUS,
            ),
            (
                strings::ONBOARDING_CHORD_CLOSE_PANE,
                strings::ONBOARDING_KEY_CLOSE_PANE,
            ),
        ],
    },
    Topic {
        name: strings::ONBOARDING_SNIPPETS_TITLE,
        steps: &[
            Step {
                title: strings::ONBOARDING_STEP_SNIPPET_LIST_TITLE,
                body: strings::ONBOARDING_STEP_SNIPPET_LIST_TEXT,
                live: &[Live::Snippets],
                done: Done::Any(&[Tag::SnippetsOpened]),
                seed: Seed::Snippet,
            },
            Step {
                title: strings::ONBOARDING_STEP_SNIPPET_RUN_TITLE,
                body: strings::ONBOARDING_STEP_SNIPPET_RUN_TEXT,
                live: &[Live::Snippets, Live::Terminal],
                done: Done::Any(&[Tag::SnippetRun]),
                seed: Seed::Snippet,
            },
            Step {
                title: strings::ONBOARDING_STEP_SNIPPET_MAKE_TITLE,
                body: strings::ONBOARDING_STEP_SNIPPET_MAKE_TEXT,
                live: &[Live::Snippets],
                done: Done::Any(&[Tag::SnippetSaved]),
                seed: Seed::Snippet,
            },
            Step {
                title: strings::ONBOARDING_STEP_SNIPPET_FIND_TITLE,
                body: strings::ONBOARDING_STEP_SNIPPET_FIND_TEXT,
                live: &[Live::Palette, Live::Settings],
                done: Done::All(&[Tag::SnippetPaletteOpened, Tag::SettingsSnippetsOpened]),
                seed: Seed::None,
            },
        ],
        keys: &[(
            strings::ONBOARDING_CHORD_SNIPPETS,
            strings::ONBOARDING_KEY_SNIPPETS,
        )],
    },
    Topic {
        name: strings::ONBOARDING_SETTINGS_TITLE,
        steps: &[Step {
            title: strings::ONBOARDING_STEP_SETTINGS_TITLE,
            body: strings::ONBOARDING_STEP_SETTINGS_TEXT,
            live: &[Live::Settings],
            done: Done::Any(&[Tag::SettingsChanged]),
            seed: Seed::None,
        }],
        keys: &[
            (
                strings::ONBOARDING_CHORD_SETTINGS,
                strings::ONBOARDING_KEY_SETTINGS,
            ),
            (
                strings::ONBOARDING_CHORD_PALETTE,
                strings::ONBOARDING_KEY_PALETTE,
            ),
        ],
    },
    Topic {
        name: strings::ONBOARDING_TERMINAL_TITLE,
        steps: &[Step {
            title: strings::ONBOARDING_STEP_TERMINAL_TITLE,
            body: strings::ONBOARDING_STEP_TERMINAL_TEXT,
            live: &[Live::Terminal],
            done: Done::Any(&[
                Tag::TerminalScrolled,
                Tag::TerminalCopied,
                Tag::TerminalPasted,
            ]),
            seed: Seed::None,
        }],
        keys: &[
            (strings::ONBOARDING_CHORD_COPY, strings::ONBOARDING_KEY_COPY),
            (
                strings::ONBOARDING_CHORD_PASTE,
                strings::ONBOARDING_KEY_PASTE,
            ),
            (
                strings::ONBOARDING_CHORD_NEXT_TAB,
                strings::ONBOARDING_KEY_NEXT_TAB,
            ),
        ],
    },
];

/// The number of steps over all topics.
pub fn step_count(topics: &[Topic]) -> usize {
    topics.iter().map(|topic| topic.steps.len()).sum()
}

/// The topic and step at a flat index.
pub fn step_at(topics: &'static [Topic], index: usize) -> Option<(&'static Topic, &'static Step)> {
    let mut at = index;
    for topic in topics {
        if at < topic.steps.len() {
            return Some((topic, &topic.steps[at]));
        }
        at -= topic.steps.len();
    }
    None
}
