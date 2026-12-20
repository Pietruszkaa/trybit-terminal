//! The popup that makes a snippet and the one that changes it.
//!
//! A snippet is a name, the text it types, and the profiles it belongs to: no profile
//! means every terminal, and more than one means each of them. The popup lives in the
//! shell; the app writes the answer into the config and into the file.
//!
//! A pin whose profile is gone is shown as well, with `(gone)` after the name, so saving a
//! snippet pinned to a missing profile does not silently drop the host it came from.

use egui::{Align, Align2, Rect, Vec2};

use crate::config::{Profile, Snippet};
use crate::theme::Theme;

use super::controls::{button, field, frame, paint};
use super::material::roles::Roles;
use super::material::type_scale;
use super::strings;

/// How wide the popup is, in logical points.
const WIDTH: f32 = 520.0;
/// The height of one short field, and the gap under it.
const FIELD: f32 = 32.0;
const GAP: f32 = 8.0;
/// The height of the field that holds the text a snippet types.
const TEXT: f32 = 96.0;

/// What the popup answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The snippet as typed; `editing` is the place it takes, or `None` for a new one.
    Save {
        editing: Option<usize>,
        snippet: Snippet,
    },
    /// The snippet at this place leaves the config.
    Delete(usize),
    /// The popup is gone and nothing changed.
    Cancel,
}

/// One popup: the values as typed, and the snippet it changes.
struct Form {
    editing: Option<usize>,
    name: String,
    text: String,
    pins: Vec<String>,
    /// The chord that runs it, in the words the file keeps.
    key: Option<String>,
    /// True while the popup waits for the chord a press on its key button asked for.
    listening: bool,
    /// Why the last chord was refused: another snippet or a window action answers it.
    refused: Option<String>,
    /// The first field takes the keys once, so a new snippet is typed at once.
    focused: bool,
}

/// Whether the popup is open, and what it holds.
#[derive(Default)]
pub struct State {
    form: Option<Form>,
    /// Where the popup was drawn on the last frame, while it is open.
    rect: Option<Rect>,
}

impl State {
    /// Opens the popup for a snippet that does not exist yet.
    pub fn open_new(&mut self) {
        self.rect = None;
        self.form = Some(Form {
            editing: None,
            name: String::new(),
            text: String::new(),
            pins: Vec::new(),
            key: None,
            listening: false,
            refused: None,
            focused: false,
        });
    }

    /// Opens the popup on the snippet at `index`, with its values in the fields.
    pub fn open_edit(&mut self, index: usize, snippet: &Snippet) {
        self.rect = None;
        self.form = Some(Form {
            editing: Some(index),
            name: snippet.name.clone(),
            text: snippet.text.clone(),
            pins: snippet.pins.clone(),
            key: snippet.key.clone(),
            listening: false,
            refused: None,
            focused: false,
        });
    }

    pub fn is_open(&self) -> bool {
        self.form.is_some()
    }

    /// True while the popup waits for the chord a press on its key button asked for.
    pub fn listening(&self) -> bool {
        self.form.as_ref().is_some_and(|form| form.listening)
    }

    /// The snippet the popup changes, if it changes one: a chord may not be the one that
    /// snippet already has.
    pub fn editing(&self) -> Option<usize> {
        self.form.as_ref().and_then(|form| form.editing)
    }

    /// The profiles the snippet in the popup is pinned to.
    pub fn pins(&self) -> Vec<String> {
        self.form
            .as_ref()
            .map(|form| form.pins.clone())
            .unwrap_or_default()
    }

    /// Takes the chord the window caught. `None` stops listening and keeps the old one.
    pub fn set_key(&mut self, chord: Option<String>) {
        if let Some(form) = &mut self.form {
            form.listening = false;
            form.refused = None;
            if chord.is_some() {
                form.key = chord;
            }
        }
    }

    /// Stops listening with the word about a chord another snippet or action answers.
    pub fn refuse_key(&mut self, why: String) {
        if let Some(form) = &mut self.form {
            form.listening = false;
            form.refused = Some(why);
        }
    }

    pub fn close(&mut self) {
        self.form = None;
        self.rect = None;
    }

    /// Where the popup was drawn on the last frame, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Draws the popup while it is open and answers what it was told, if anything.
    /// `profiles` are the tiles a snippet can belong to, and `snippets` is the list the
    /// name must be unique against.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        profiles: &[Profile],
        snippets: &[Snippet],
    ) -> Option<Answer> {
        let form = self.form.as_mut()?;
        let mut answer = None;
        let inner = egui::Area::new(egui::Id::new("snippet-form"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let roles = Roles::of(theme);
                let frame = frame::popup(theme).inner_margin(egui::Margin::same(20));
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    ui.visuals_mut().override_text_color = Some(paint::colour(roles.on_surface));
                    ui.spacing_mut().interact_size.y = 28.0;
                    ui.spacing_mut().item_spacing = Vec2::new(GAP, GAP);
                    let title = if form.editing.is_some() {
                        strings::SNIPPET_EDIT
                    } else {
                        strings::SNIPPET_NEW
                    };
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(title).font(type_scale::Style::TitleMedium.font()),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let close = button::Button::new(strings::POPUP_CLOSE)
                                .kind(button::Kind::Text)
                                .show(ui, theme);
                            if close.clicked() {
                                answer = Some(Answer::Cancel);
                            }
                        });
                    });
                    ui.add_space(6.0);

                    // The first field takes the keys once, so a new snippet is typed at
                    // once. Asking every frame would take them back from the text field
                    // below, which is why the flag is read before it is set.
                    ui.label(label(theme, strings::SNIPPET_FORM_NAME));
                    let name = field::text_field(
                        ui,
                        theme,
                        WIDTH,
                        FIELD,
                        &mut form.name,
                        strings::SNIPPET_FORM_NAME,
                        true,
                    );
                    if !form.focused {
                        name.request_focus();
                        form.focused = true;
                    }
                    ui.add_space(4.0);
                    ui.label(label(theme, strings::SNIPPET_FORM_TEXT));
                    field::text_area(
                        ui,
                        theme,
                        WIDTH,
                        TEXT,
                        &mut form.text,
                        strings::SNIPPET_FORM_TEXT,
                        true,
                    );
                    ui.add_space(4.0);

                    // The profiles it belongs to: none is every terminal, and more than
                    // one is each of them.
                    ui.label(label(theme, strings::SNIPPET_FORM_PROFILES));
                    ui.horizontal_wrapped(|ui| {
                        for profile in profiles {
                            let on = form.pins.contains(&profile.name);
                            let kind = if on {
                                button::Kind::Tonal
                            } else {
                                button::Kind::Outlined
                            };
                            if button::Button::new(&profile.name)
                                .kind(kind)
                                .show(ui, theme)
                                .clicked()
                            {
                                if on {
                                    form.pins.retain(|pin| *pin != profile.name);
                                } else {
                                    form.pins.push(profile.name.clone());
                                }
                            }
                        }
                        // A pin whose profile is gone keeps its place and its name, so a
                        // snippet pinned to a missing profile is not changed by saving it.
                        let gone: Vec<String> = form
                            .pins
                            .iter()
                            .filter(|pin| !profiles.iter().any(|profile| profile.name == **pin))
                            .cloned()
                            .collect();
                        for pin in gone {
                            let word = format!("{pin} ({})", strings::SNIPPET_GONE);
                            if button::Button::new(&word)
                                .kind(button::Kind::Tonal)
                                .show(ui, theme)
                                .clicked()
                            {
                                form.pins.retain(|kept| *kept != pin);
                            }
                        }
                    });
                    ui.label(
                        egui::RichText::new(strings::SNIPPET_FORM_ANY)
                            .font(type_scale::Style::BodySmall.font())
                            .color(paint::colour(roles.on_surface_variant)),
                    );
                    ui.add_space(4.0);

                    // The chord that runs it. A press on the button starts listening and
                    // the app catches the next key, so the popup never reads the keyboard
                    // itself and a chord cannot land in the text field.
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            Vec2::new(90.0, FIELD),
                            egui::Label::new(label(theme, strings::SNIPPET_KEY)),
                        );
                        let word = if form.listening {
                            strings::SETTINGS_KEYS_PRESS
                        } else {
                            form.key.as_deref().unwrap_or(strings::SNIPPET_NO_KEY)
                        };
                        if button::Button::new(word)
                            .kind(button::Kind::Outlined)
                            .show(ui, theme)
                            .clicked()
                        {
                            form.listening = !form.listening;
                            form.refused = None;
                        }
                        if form.key.is_some()
                            && !form.listening
                            && button::Button::new(strings::PROFILE_KEY_CLEAR)
                                .kind(button::Kind::Text)
                                .show(ui, theme)
                                .clicked()
                        {
                            form.key = None;
                        }
                    });
                    if let Some(why) = &form.refused {
                        ui.colored_label(paint::colour(roles.error), why);
                    }
                    ui.add_space(4.0);

                    let named = form.name.trim();
                    let issue = form_issue(
                        snippets,
                        form.editing,
                        named,
                        &form.text,
                        form.key.as_deref(),
                        &form.pins,
                    );
                    let ready = issue.is_none();
                    if let Some(word) = issue {
                        ui.colored_label(paint::colour(roles.error), word);
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        if button::Button::new(strings::PROFILE_CANCEL)
                            .kind(button::Kind::Text)
                            .show(ui, theme)
                            .clicked()
                        {
                            answer = Some(Answer::Cancel);
                        }
                        if let Some(index) = form.editing {
                            if button::Button::new(strings::SNIPPET_DELETE)
                                .kind(button::Kind::Danger)
                                .show(ui, theme)
                                .clicked()
                            {
                                answer = Some(Answer::Delete(index));
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let word = if form.editing.is_some() {
                                strings::PROFILE_SAVE
                            } else {
                                strings::PROFILE_CREATE
                            };
                            if button::Button::new(word)
                                .enabled(ready)
                                .show(ui, theme)
                                .clicked()
                            {
                                answer = Some(Answer::Save {
                                    editing: form.editing,
                                    snippet: Snippet {
                                        name: named.to_string(),
                                        text: form.text.trim().to_string(),
                                        pins: form.pins.clone(),
                                        key: form.key.clone(),
                                    },
                                });
                            }
                        });
                    });
                });
            });

        if answer.is_some() {
            self.form = None;
            self.rect = None;
        } else {
            self.rect = Some(inner.response.rect);
        }
        answer
    }
}

/// Why a snippet form cannot be saved yet, or `None` when Save may go ahead. It checks
/// the rules the demo shows: a unique name, some text, and a key no overlapping snippet
/// holds. A key the window itself answers is refused when the chord is caught, with the
/// action's name.
pub fn form_issue(
    snippets: &[Snippet],
    editing: Option<usize>,
    name: &str,
    text: &str,
    key: Option<&str>,
    pins: &[String],
) -> Option<&'static str> {
    let named = name.trim();
    let taken = snippets
        .iter()
        .enumerate()
        .any(|(index, snippet)| snippet.name == named && Some(index) != editing);
    if taken {
        return Some(strings::SNIPPET_NAME_TAKEN);
    }
    let key_taken = key.is_some_and(|key| {
        snippets.iter().enumerate().any(|(index, snippet)| {
            Some(index) != editing
                && snippet
                    .key
                    .as_deref()
                    .is_some_and(|held| crate::keys::Chord::same(held, key))
                && crate::config::share_pins(pins, &snippet.pins)
        })
    });
    if key_taken {
        return Some(strings::SNIPPET_KEY_TAKEN);
    }
    if named.is_empty() || text.trim().is_empty() {
        return Some(strings::SNIPPET_NO_TEXT);
    }
    None
}

/// A field's name, in the size the rest of the popup uses.
fn label(theme: &Theme, text: &str) -> egui::RichText {
    let roles = Roles::of(theme);
    egui::RichText::new(text)
        .font(type_scale::Style::BodySmall.font())
        .color(paint::colour(roles.on_surface_variant))
}
