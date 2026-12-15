//! The command palette: one search list over every window action.
//!
//! It is drawn with egui in the same frame as the bar, as a panel near the top of the
//! window: a field for the query, then the actions whose words match it, each with the
//! chord that also runs it. Enter or a press on a row runs the selected row, and Escape or
//! a press outside closes the palette.

use egui::{Align, Align2, Color32, Key, Modifiers, Rect, ScrollArea, Sense, Stroke, Vec2};

use crate::config::Config;
use crate::keys::Action as KeyAction;
use crate::mux::Direction;
use crate::theme::Theme;

use super::strings;
use super::title_bar::Tab;

/// The panel's width in logical points.
const WIDTH: f32 = 520.0;
/// The search field's height, and the height of one row.
const FIELD: f32 = 32.0;
const ROW: f32 = 28.0;
/// Room left and right of a row's words.
const PAD: f32 = 10.0;
/// How many rows the list shows before it scrolls.
const ROWS: usize = 10;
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
    /// Moves the focus to the pane next in that direction.
    Focus(Direction),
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
}

fn entry(action: Action, label: &str, chord: Option<&str>) -> Entry {
    Entry {
        action,
        label: label.to_string(),
        chord: chord.map(str::to_string),
    }
}

/// Every action the window offers, in the order the palette lists them.
pub fn entries(config: &Config, tabs: &[Tab]) -> Vec<Entry> {
    let mut out = Vec::new();
    for action in KeyAction::ALL {
        if action == KeyAction::Palette {
            continue;
        }
        let chord = config.keys.chord(action);
        out.push(Entry {
            action: Action::Key(action),
            label: action.label().to_string(),
            chord: (!chord.is_empty()).then(|| chord.to_string()),
        });
    }
    out.push(entry(
        Action::NextTab,
        strings::PALETTE_NEXT_TAB,
        Some("Ctrl+Tab"),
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
        });
    }
    out.push(entry(Action::CloseTab, strings::PALETTE_CLOSE_TAB, None));
    for (direction, words, chord) in [
        (Direction::Left, strings::PALETTE_FOCUS_LEFT, "Alt+Left"),
        (Direction::Right, strings::PALETTE_FOCUS_RIGHT, "Alt+Right"),
        (Direction::Up, strings::PALETTE_FOCUS_UP, "Alt+Up"),
        (Direction::Down, strings::PALETTE_FOCUS_DOWN, "Alt+Down"),
    ] {
        out.push(entry(Action::Focus(direction), words, Some(chord)));
    }
    out.push(entry(
        Action::ResizeLeft,
        strings::PALETTE_RESIZE_LEFT,
        Some("Ctrl+Shift+Left"),
    ));
    out.push(entry(
        Action::ResizeRight,
        strings::PALETTE_RESIZE_RIGHT,
        Some("Ctrl+Shift+Right"),
    ));
    out.push(entry(
        Action::ScrollBack,
        strings::PALETTE_SCROLL_BACK,
        Some("Shift+PageUp"),
    ));
    out.push(entry(
        Action::ScrollForward,
        strings::PALETTE_SCROLL_FORWARD,
        Some("Shift+PageDown"),
    ));
    out.push(entry(
        Action::ScrollBottom,
        strings::PALETTE_SCROLL_BOTTOM,
        Some("Shift+End"),
    ));
    out.push(entry(Action::NewProfile, strings::PROFILE_NEW, None));
    for (index, profile) in config.profiles.iter().enumerate() {
        out.push(Entry {
            action: Action::OpenProfile(index),
            label: format!("{}: {}", strings::PALETTE_OPEN_PROFILE, profile.name),
            chord: None,
        });
        out.push(Entry {
            action: Action::EditProfile(index),
            label: format!("{}: {}", strings::PALETTE_EDIT_PROFILE, profile.name),
            chord: None,
        });
        out.push(Entry {
            action: Action::DeleteProfile(index),
            label: format!("{}: {}", strings::PALETTE_DELETE_PROFILE, profile.name),
            chord: None,
        });
    }
    out.push(entry(Action::NewSnippet, strings::SNIPPET_NEW, None));
    for (index, snippet) in config.snippets.iter().enumerate() {
        out.push(Entry {
            action: Action::RunSnippet(index),
            label: format!("{}: {}", strings::PALETTE_RUN_SNIPPET, snippet.name),
            chord: snippet.key.clone(),
        });
    }
    for name in Theme::names() {
        out.push(Entry {
            action: Action::Theme(name.to_string()),
            label: format!("{}: {name}", strings::PALETTE_THEME),
            chord: None,
        });
    }
    out
}

/// True while `query` is empty or its words, in any case, are in the row's label or chord.
fn matches(entry: &Entry, query: &str) -> bool {
    if query.trim().is_empty() {
        return true;
    }
    let query = query.to_lowercase();
    entry.label.to_lowercase().contains(&query)
        || entry
            .chord
            .as_deref()
            .is_some_and(|chord| chord.to_lowercase().contains(&query))
}

/// Whether the palette is out, what is typed in it, and what it drew last frame.
#[derive(Default)]
pub struct State {
    open: bool,
    query: String,
    /// The place in the filtered list the keyboard is on.
    selected: usize,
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
        let shown = all
            .iter()
            .filter(|entry| matches(entry, &self.query))
            .count();
        if shown == 0 {
            self.selected = 0;
        } else if self.selected >= shown {
            self.selected = shown - 1;
        }
        let mut moved = false;
        if shown > 0 {
            if down {
                self.selected = (self.selected + 1) % shown;
                moved = true;
            }
            if up {
                self.selected = (self.selected + shown - 1) % shown;
                moved = true;
            }
        }
        if enter && shown > 0 {
            let action = all
                .iter()
                .filter(|entry| matches(entry, &self.query))
                .nth(self.selected)
                .map(|entry| entry.action.clone());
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
                    }
                    ui.add_space(4.0);
                    let shown: Vec<&Entry> = all
                        .iter()
                        .filter(|entry| matches(entry, &self.query))
                        .collect();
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
                        ScrollArea::vertical()
                            .max_height(ROW * ROWS as f32)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                                for (index, entry) in shown.iter().enumerate() {
                                    let (rect, response) = ui
                                        .allocate_exact_size(Vec2::new(WIDTH, ROW), Sense::click());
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
                                    if moved && selected {
                                        ui.scroll_to_rect(rect, Some(Align::Center));
                                    }
                                    if response.clicked() {
                                        chosen = Some(entry.action.clone());
                                    }
                                }
                            });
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
