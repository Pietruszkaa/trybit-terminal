//! The parts of the window that are not the terminal grid: the title bar now, the
//! sidebar, the palette and the settings panel next.
//!
//! The shell is drawn with egui and the terminal grid with our own painter, in one render
//! pass and one frame. See ADR 0008. Every colour comes from the theme tokens and every
//! word from `strings`.

pub mod context_menu;
pub mod icons;
pub mod layout;
pub mod shell;
pub mod status_bar;
pub mod strings;
pub mod title_bar;

/// What one frame of the shell answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    /// A press on the title bar.
    Bar(title_bar::Action),
    /// A choice from the terminal's own menu.
    Terminal(context_menu::Item),
}
