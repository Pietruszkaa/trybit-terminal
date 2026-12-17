//! The command palette: one search list over every window action.
//!
//! It is drawn with egui in the same frame as the bar, as a panel near the top of the
//! window: a field for the query, then the actions whose words match it, each with the
//! chord that also runs it. Enter or a press on a row runs the selected row, and Escape or
//! a press outside closes the palette.

use egui::{Align2, Color32, Key, Modifiers, Rect, Sense, Stroke, Vec2};

use crate::config::Config;
use crate::keys::Action as KeyAction;
use crate::mux::Side;
use crate::theme::Theme;

use super::strings;
use super::title_bar::Tab;

/// The panel's width in logical points.
const WIDTH: f32 = 640.0;
/// The search field's height, and the height of one row.
const FIELD: f32 = 32.0;
const ROW: f32 = 28.0;
/// Room left and right of a row's words.
const PAD: f32 = 10.0;
/// How many rows the list shows before it scrolls, and the gap between two rows.
const ROWS: usize = 10;
const GAP: f32 = 2.0;
/// The frame's own margin around the panel.
const MARGIN: f32 = 6.0;
/// How far below the window's top edge the panel sits.
const TOP: f32 = 72.0;

/// One action the palette can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// One of the window's own actions, as the Keys group lists them.
    Key(KeyAction),
    NextTab,
    PreviousTab,
    /// Shows the tab at `index`.
    SelectTab(usize),
    /// Closes the active tab and its panes.
    CloseTab,
    /// Splits the focused pane and puts the new pane on that side.
    Split(Side),
    /// Puts the focused pane's working directory on the clipboard.
    CopyPath,
    /// Writes the visible screen to a file.
    ExportFile,
    ResizeLeft,
    ResizeRight,
    ScrollBack,
    ScrollForward,
    ScrollBottom,
    /// Opens a tab for the profile at `index`, or shows the one it has.
    OpenProfile(usize),
    /// Opens the profile popup on the profile at `index`.
    EditProfile(usize),
    /// Takes the profile at `index` out of the config.
    DeleteProfile(usize),
    NewProfile,
    NewSnippet,
    /// Types the snippet at `index` into the focused pane.
    RunSnippet(usize),
    /// Switches to the theme of that name.
    Theme(String),
}

/// One row the palette draws.
pub struct Entry {
    pub action: Action,
    pub label: String,
    /// The chord that also runs it, when one does.
    pub chord: Option<String>,
    /// How recently this profile was opened, 0 being the newest.
    pub recent: Option<usize>,
}

fn entry(action: Action, label: &str, chord: Option<&str>) -> Entry {
    Entry {
        action,
        label: label.to_string(),
        chord: chord.map(str::to_string),
        recent: None,
    }
}

/// Every action the window offers, in the order the palette lists them.
pub fn entries(config: &Config, tabs: &[Tab]) -> Vec<Entry> {
    let chord = |action: KeyAction| {
        let text = config.keys.chord(action);
        (!text.is_empty()).then(|| text.to_string())
    };
    let mut out = Vec::new();
    for action in KeyAction::ALL {
        // The palette itself has no row, and the two split keys are listed as the four
        // sides below, beside the other sides only the terminal's menu has.
        if matches!(
            action,
            KeyAction::Palette | KeyAction::SplitHorizontal | KeyAction::SplitVertical
        ) {
            continue;
        }
        out.push(Entry {
            action: Action::Key(action),
            label: action.label().to_string(),
            chord: chord(action),
            recent: None,
        });
    }
    // Right and down carry the two split keys; left and up have no chord.
    for (side, label, chord) in [
        (
            Side::Right,
            strings::PALETTE_SPLIT_RIGHT,
            chord(KeyAction::SplitHorizontal),
        ),
        (Side::Left, strings::PALETTE_SPLIT_LEFT, None),
        (Side::Up, strings::PALETTE_SPLIT_UP, None),
        (
            Side::Down,
            strings::PALETTE_SPLIT_DOWN,
            chord(KeyAction::SplitVertical),
        ),
    ] {
        out.push(entry(Action::Split(side), label, chord.as_deref()));
    }
    out.push(entry(Action::CopyPath, strings::PALETTE_COPY_PATH, None));
    out.push(entry(Action::ExportFile, strings::PALETTE_EXPORT, None));
    out.push(entry(
        Action::NextTab,
        strings::PALETTE_NEXT_TAB,
        Some(strings::PALETTE_CHORD_NEXT_TAB),
    ));
    out.push(entry(
        Action::PreviousTab,
        strings::PALETTE_PREVIOUS_TAB,
        None,
    ));
    for (index, tab) in tabs.iter().enumerate() {
        out.push(Entry {
            action: Action::SelectTab(index),
            label: format!("{} {}: {}", strings::PALETTE_TAB, index + 1, tab.title),
            chord: None,
            recent: None,
        });
    }
    out.push(entry(Action::CloseTab, strings::PALETTE_CLOSE_TAB, None));
    out.push(entry(
        Action::ResizeLeft,
        strings::PALETTE_RESIZE_LEFT,
        Some(strings::PALETTE_CHORD_RESIZE_LEFT),
    ));
    out.push(entry(
        Action::ResizeRight,
        strings::PALETTE_RESIZE_RIGHT,
        Some(strings::PALETTE_CHORD_RESIZE_RIGHT),
    ));
    out.push(entry(
        Action::ScrollBack,
        strings::PALETTE_SCROLL_BACK,
        Some(strings::PALETTE_CHORD_SCROLL_BACK),
    ));
    out.push(entry(
        Action::ScrollForward,
        strings::PALETTE_SCROLL_FORWARD,
        Some(strings::PALETTE_CHORD_SCROLL_FORWARD),
    ));
    out.push(entry(
        Action::ScrollBottom,
        strings::PALETTE_SCROLL_BOTTOM,
        Some(strings::PALETTE_CHORD_SCROLL_BOTTOM),
    ));
    out.push(entry(Action::NewProfile, strings::PROFILE_NEW, None));
    for (index, profile) in config.profiles.iter().enumerate() {
        let recent = config
            .recent_profiles
            .iter()
            .position(|name| name == &profile.name);
        out.push(Entry {
            action: Action::OpenProfile(index),
            label: format!("{}: {}", strings::PALETTE_OPEN_PROFILE, profile.name),
            chord: None,
            recent,
        });
        out.push(Entry {
            action: Action::EditProfile(index),
            label: format!("{}: {}", strings::PALETTE_EDIT_PROFILE, profile.name),
            chord: None,
            recent: None,
        });
        out.push(Entry {
            action: Action::DeleteProfile(index),
            label: format!("{}: {}", strings::PALETTE_DELETE_PROFILE, profile.name),
            chord: None,
            recent: None,
        });
    }
    out.push(entry(Action::NewSnippet, strings::SNIPPET_NEW, None));
    for (index, snippet) in config.snippets.iter().enumerate() {
        out.push(Entry {
            action: Action::RunSnippet(index),
            label: format!("{}: {}", strings::PALETTE_RUN_SNIPPET, snippet.name),
            chord: snippet.key.clone(),
            recent: None,
        });
    }
    for name in Theme::names() {
        out.push(Entry {
            action: Action::Theme(name.to_string()),
            label: format!("{}: {name}", strings::PALETTE_THEME),
            chord: None,
            recent: None,
        });
    }
    out
}

/// How well `query` matches a row, or `None` when it does not. The label and the chord
/// are both tried; the better match wins.
fn matches(entry: &Entry, query: &str) -> Option<i32> {
    let label = crate::profile::score(&entry.label, query);
    let chord = entry
        .chord
        .as_deref()
        .and_then(|chord| crate::profile::score(chord, query));
    let score = match (label, chord) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }?;
    if query.trim().is_empty() {
        return Some(score);
    }
    let bonus = entry
        .recent
        .map(|rank| 12usize.saturating_sub(rank) as i32)
        .unwrap_or(0);
    Some(score + bonus)
}

/// The rows that match `query`, best first. The sort is stable, so rows with the same
/// score keep the order `entries` gave them: `Open profile` stays above `Edit profile`.
fn ranked<'a>(all: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    let mut scored: Vec<(i32, &Entry)> = all
        .iter()
        .filter_map(|entry| matches(entry, query).map(|score| (score, entry)))
        .collect();
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    scored.into_iter().map(|(_, entry)| entry).collect()
}

/// Whether the palette is out, what is typed in it, and what it drew last frame.
#[derive(Default)]
pub struct State {
    open: bool,
    query: String,
    /// The place in the filtered list the keyboard is on.
    selected: usize,
    /// The first row the list shows: the window of rows moves with the selection.
    scroll: usize,
    /// The wheel's points that are not a whole row yet.
    scroll_acc: f32,
    /// The search field asks for the keys on the first frame the palette is out.
    focus: bool,
    rect: Option<Rect>,
}

impl State {
    /// Opens the palette with an empty query.
    pub fn open(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected = 0;
        self.scroll = 0;
        self.scroll_acc = 0.0;
        self.focus = true;
        self.rect = None;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.selected = 0;
        self.scroll = 0;
        self.scroll_acc = 0.0;
        self.focus = false;
        self.rect = None;
    }

    /// Where the panel was drawn on the last frame, while it is out.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Draws the palette while it is out and answers the action it was given, if any.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        config: &Config,
        tabs: &[Tab],
    ) -> Option<Action> {
        if !self.open {
            return None;
        }
        // The keys the palette reads are taken before any widget sees them, so the search
        // field never moves its own cursor on an arrow or adds a line on Enter.
        let down = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown));
        let up = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp));
        let enter = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            self.close();
            return None;
        }
        let all = entries(config, tabs);
        let shown = ranked(&all, &self.query);
        let count = shown.len();
        if count == 0 {
            self.selected = 0;
        } else if self.selected >= count {
            self.selected = count - 1;
        }
        if count > 0 {
            if down {
                self.selected = (self.selected + 1) % count;
            }
            if up {
                self.selected = (self.selected + count - 1) % count;
            }
        }
        if enter && count > 0 {
            let action = shown.get(self.selected).map(|entry| entry.action.clone());
            self.close();
            return action;
        }

        let font = egui::FontId::proportional(14.0);
        let small = egui::FontId::proportional(12.0);
        let frame = egui::Frame::popup(&ctx.style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .fill(colour(theme.ui.surface))
            .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
        let mut chosen = None;
        let output = egui::Area::new(egui::Id::new("palette"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, TOP))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    let before = self.query.clone();
                    let response = ui.add_sized(
                        Vec2::new(WIDTH, FIELD),
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::new("palette-query"))
                            .hint_text(strings::PALETTE_TITLE),
                    );
                    if self.focus {
                        response.request_focus();
                        self.focus = false;
                    }
                    // A new query starts again at the first row that matches it.
                    if self.query != before {
                        self.selected = 0;
                        self.scroll = 0;
                        self.scroll_acc = 0.0;
                    }
                    ui.add_space(4.0);
                    // Read the query again after the field has taken this frame's text, so
                    // the list shrinks and grows in the same frame the typing changes it.
                    let shown = ranked(&all, &self.query);
                    if shown.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(strings::PALETTE_NONE)
                                .size(13.0)
                                .color(colour(theme.ui.text_muted)),
                        );
                        ui.add_space(6.0);
                    } else {
                        if self.selected >= shown.len() {
                            self.selected = shown.len() - 1;
                        }
                        // The list shows a window of rows and moves it with the selection,
                        // so the panel is as tall as the rows it shows: a search that
                        // narrows the list shrinks it, and clearing the search grows it
                        // back.
                        let visible = shown.len().min(ROWS);
                        if self.selected < self.scroll {
                            self.scroll = self.selected;
                        }
                        if self.selected >= self.scroll + visible {
                            self.scroll = self.selected + 1 - visible;
                        }
                        let last = shown.len().saturating_sub(visible);
                        self.scroll = self.scroll.min(last);
                        let stride = ROW + GAP;
                        let height =
                            visible as f32 * ROW + (visible.saturating_sub(1)) as f32 * GAP;
                        let (outer, _) =
                            ui.allocate_exact_size(Vec2::new(WIDTH, height), Sense::hover());
                        // A wheel over the list moves the window by whole rows.
                        if ui.rect_contains_pointer(outer) {
                            let delta = ui.input(|input| input.smooth_scroll_delta.y);
                            self.scroll_acc += delta;
                            let rows = (self.scroll_acc / stride).trunc();
                            if rows != 0.0 {
                                self.scroll_acc -= rows * stride;
                                let next = self.scroll as isize - rows as isize;
                                self.scroll = next.clamp(0, last as isize) as usize;
                            }
                        }
                        let mut y = outer.top();
                        for (offset, entry) in
                            shown[self.scroll..self.scroll + visible].iter().enumerate()
                        {
                            let index = self.scroll + offset;
                            let rect = Rect::from_min_size(
                                egui::pos2(outer.left(), y),
                                Vec2::new(WIDTH, ROW),
                            );
                            let response = ui.interact(
                                rect,
                                egui::Id::new(("palette-row", index)),
                                Sense::click(),
                            );
                            let selected = index == self.selected;
                            if selected {
                                ui.painter().rect_filled(
                                    rect,
                                    egui::CornerRadius::same(5),
                                    colour(theme.ui.accent),
                                );
                            } else if response.hovered() {
                                self.selected = index;
                                ui.painter().rect_filled(
                                    rect,
                                    egui::CornerRadius::same(5),
                                    colour(theme.ui.surface_2),
                                );
                            }
                            let ink = if selected {
                                theme.ui.accent_contrast
                            } else {
                                theme.ui.text
                            };
                            ui.painter().text(
                                egui::pos2(rect.left() + PAD, rect.center().y),
                                Align2::LEFT_CENTER,
                                &entry.label,
                                font.clone(),
                                colour(ink),
                            );
                            if let Some(chord) = &entry.chord {
                                ui.painter().text(
                                    egui::pos2(rect.right() - PAD, rect.center().y),
                                    Align2::RIGHT_CENTER,
                                    chord,
                                    small.clone(),
                                    colour(if selected {
                                        theme.ui.accent_contrast
                                    } else {
                                        theme.ui.text_muted
                                    }),
                                );
                            }
                            if response.clicked() {
                                chosen = Some(entry.action.clone());
                            }
                            y += stride;
                        }
                    }
                });
            });
        let rect = output.response.rect;
        self.rect = Some(rect);
        if chosen.is_some() {
            self.close();
            return chosen;
        }
        let pressed = ctx.input(|input| input.pointer.any_pressed());
        let outside = ctx
            .input(|input| input.pointer.interact_pos())
            .is_some_and(|at| !rect.contains(at));
        if pressed && outside {
            self.close();
        }
        None
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
