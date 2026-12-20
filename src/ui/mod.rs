//! The parts of the window that are not the terminal grid: the title bar, the sidebar,
//! the status bar, the settings panel and the profile's popups.
//!
//! The shell is drawn with egui and the terminal grid with our own painter, in one render
//! pass and one frame. See ADR 0008. Every colour comes from the theme tokens and every
//! word from `strings`.

pub mod context_menu;
pub mod controls;
pub mod corners;
pub mod icons;
pub mod layout;
pub mod material;
pub mod palette;
pub mod profile_form;
pub mod profile_menu;
pub mod session_notice;
pub mod settings;
pub mod shell;
pub mod sidebar;
pub mod snippet_form;
pub mod snippet_list;
pub mod snippet_palette;
pub mod status_bar;
pub mod strings;
pub mod style;
pub mod switcher;
pub mod tab_menu;
pub mod title_bar;
pub mod walkthrough;

/// What one frame of the shell answered.
#[derive(Debug, Clone, PartialEq)]
pub enum Chosen {
    /// A press on the title bar.
    Bar(title_bar::Action),
    /// A choice from the terminal's own menu.
    Terminal(context_menu::Item),
    /// A press on the sidebar, which includes a right press on a profile's tile.
    Sidebar(sidebar::Event),
    /// A choice from a profile's own menu.
    ProfileMenu(profile_menu::Item),
    /// What the profile popup answered.
    Profile(profile_form::Answer),
    /// A press in the snippet list: run one, or open the form.
    Snippets(snippet_list::Event),
    /// What the snippet popup answered.
    Snippet(snippet_form::Answer),
    /// A snippet chosen from the snippet group palette: its config index.
    SnippetRun(usize),
    /// The action the command palette chose.
    Palette(palette::Action),
    /// A press on a row of the tab switcher: the tab at that index.
    Switcher(usize),
    /// One setting the panel changed.
    Settings(settings::Change),
    /// The answer to the broken session file notice.
    Session(session_notice::Choice),
    /// The first-run walkthrough was dismissed.
    OnboardingDone,
}
