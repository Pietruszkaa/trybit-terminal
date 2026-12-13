//! The title bar: the logo dots, the tabs, and the new-tab button, in one row.
//!
//! The bar is the window's own title bar, not the desktop's. It carries the tab strip
//! and little else, as `docs/ui-brief.md` asks. It draws into the same cell grid as the
//! terminal, so the renderer needs no second drawing path.
//!
//! Painting and clicking come from one list of spans: a label and the meaning of a click
//! on it are built together, so the picture and the hit test cannot drift apart.

use crate::colour::Colour;
use crate::emulator::Cell;
use crate::mux::{Mux, PaneId};
use crate::theme::Theme;

use super::strings;

/// The rows the title bar takes at the top of the window.
pub const HEIGHT: u16 = 1;

/// What a click on the bar means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Show this tab.
    FocusTab(usize),
    /// Close this tab and its panes.
    CloseTab(usize),
    /// Add a tab.
    NewTab,
}

/// One run of cells that share a meaning.
struct Span {
    x: u16,
    cells: Vec<Cell>,
    action: Option<Action>,
}

/// The bar for one frame: the cells it draws and the clicks it takes.
pub struct Bar {
    spans: Vec<Span>,
    width: u16,
    background: Colour,
    muted: Colour,
}

fn cell(ch: char, fg: Colour, bg: Colour, bold: bool) -> Cell {
    Cell {
        ch,
        fg,
        bg,
        bold,
        italic: false,
        underline: false,
    }
}

impl Bar {
    /// Builds the bar for `mux` at `width` columns. `title` gives a pane's name; an empty
    /// one shows `strings::FALLBACK_TITLE`.
    pub fn new(mux: &Mux, width: u16, theme: &Theme, title: impl Fn(PaneId) -> String) -> Self {
        let ui = &theme.ui;
        let mut spans = Vec::new();

        // The logo: three dots in the brand colours, then one space before the tabs.
        let mut logo = vec![cell(strings::BLANK, ui.text_muted, ui.surface, false)];
        for (index, dot) in strings::LOGO_DOTS.iter().enumerate() {
            let led = [ui.led1, ui.led2, ui.led3][index.min(2)];
            logo.push(cell(*dot, led, ui.surface, false));
        }
        logo.push(cell(strings::AFTER_LOGO, ui.text_muted, ui.surface, false));
        spans.push(Span {
            x: 0,
            cells: logo,
            action: None,
        });
        let mut x = spans[0].cells.len() as u16;

        // The tab strip. The last column is the new-tab button, so tabs stop before it.
        let room = width.saturating_sub(1);
        for (index, tab) in mux.tabs().iter().enumerate() {
            if x >= room {
                break;
            }
            let name = title(tab.focus);
            let title = if name.is_empty() {
                strings::FALLBACK_TITLE
            } else {
                &name
            };
            let active = index == mux.active();
            let (fg, bg) = if active {
                (ui.accent_contrast, ui.accent)
            } else {
                (ui.text_muted, ui.surface)
            };
            // The label is cut to the room that is left, so a long title cannot hide the
            // button or push a tab over the edge.
            let label = format!("{}:{title}", index + 1);
            let mut cells: Vec<Cell> = label
                .chars()
                .take((room - x) as usize)
                .map(|ch| cell(ch, fg, bg, active))
                .collect();
            if cells.is_empty() {
                break;
            }
            let whole = cells.len() == label.chars().count();
            let at = x;
            x += cells.len() as u16;
            spans.push(Span {
                x: at,
                cells: std::mem::take(&mut cells),
                action: Some(Action::FocusTab(index)),
            });
            // The cross answers a click on its own, so it gets its own span. It is drawn
            // only when the whole label fits: half a label is no place for a button.
            if active && whole && x < room {
                spans.push(Span {
                    x,
                    cells: vec![cell(strings::CLOSE_TAB, fg, bg, true)],
                    action: Some(Action::CloseTab(index)),
                });
                x += 1;
            }
            // One space after the tab, so two neighbouring labels do not run together.
            if x < room {
                spans.push(Span {
                    x,
                    cells: vec![cell(strings::BLANK, fg, bg, active)],
                    action: Some(Action::FocusTab(index)),
                });
                x += 1;
            }
        }

        Self {
            spans,
            width,
            background: ui.surface,
            muted: ui.text_muted,
        }
    }

    /// The cells of the whole bar, `width` of them.
    pub fn row(&self) -> Vec<Cell> {
        let mut row =
            vec![cell(strings::BLANK, self.muted, self.background, false); self.width as usize];
        for span in &self.spans {
            for (offset, drawn) in span.cells.iter().enumerate() {
                let at = span.x as usize + offset;
                if at < row.len() {
                    row[at] = drawn.clone();
                }
            }
        }
        // The new-tab button sits in the last column, so it never moves with the tabs.
        if let Some(last) = row.last_mut() {
            *last = cell(strings::NEW_TAB, self.muted, self.background, false);
        }
        row
    }

    /// What a click at column `x` does, if anything.
    pub fn hit(&self, x: u16) -> Option<Action> {
        if self.width == 0 {
            return None;
        }
        if x >= self.width - 1 {
            return Some(Action::NewTab);
        }
        self.spans
            .iter()
            .find(|span| x >= span.x && x < span.x + span.cells.len() as u16)
            .and_then(|span| span.action)
    }
}
