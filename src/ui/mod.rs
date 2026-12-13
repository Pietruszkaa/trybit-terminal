//! The parts of the window that are not the terminal grid: the title bar now, the
//! sidebar, the palette and the settings panel next. Each one draws into the same cell
//! grid as the terminal, so there is one drawing path and one set of tokens.

pub mod strings;
pub mod title_bar;
