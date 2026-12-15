//! The sidebar's snippet list: what a press on the snippets tile opens.
//!
//! Two groups: the snippets of the profile the focused tab was opened with, and the ones
//! that belong to no profile, which run in any terminal. A press runs a snippet in the
//! focused pane, and a `Ctrl` press also presses Enter, as `docs/ui-brief.md` says. A right
//! press opens the form on the snippet, where it can be changed or taken away.

use egui::{Align2, Color32, CursorIcon, Pos2, Rect, Stroke, Vec2};

use crate::theme::Theme;

use super::strings;

/// The narrowest the list gets, in logical points. A longer name or text widens it.
const MIN_WIDTH: f32 = 240.0;
/// The height of one snippet's row, and of a group's name.
const ROW: f32 = 26.0;
const HEADING: f32 = 22.0;
/// Room left and right of a row's words.
const PAD: f32 = 10.0;
/// The frame's own margin.
const MARGIN: f32 = 6.0;
/// How many characters of a snippet's text a row keeps.
const TEXT: usize = 34;

/// One snippet the list draws.
pub struct Row<'a> {
    /// Its place in the config's list, which is what an answer names.
    pub index: usize,
    pub name: &'a str,
    pub text: &'a str,
}

/// What one frame of the list asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Runs the snippet at `index` in the focused pane; `enter` also presses Enter.
    Run { index: usize, enter: bool },
    /// The form opens on a snippet that does not exist yet.
    New,
    /// The form opens on the snippet at `index`.
    Edit(usize),
}

/// Where the list is, and what it drew last frame.
#[derive(Default)]
pub struct State {
    at: Option<Pos2>,
    rect: Option<Rect>,
    /// The press that opened the list must not close it.
    just_opened: bool,
}

impl State {
    /// Opens the list at `at`, a point in logical pixels. Its bottom right corner sits
    /// there, so it grows up and left from the snippets tile.
    pub fn open(&mut self, at: Pos2) {
        self.at = Some(at);
        self.rect = None;
        self.just_opened = true;
    }

    pub fn is_open(&self) -> bool {
        self.at.is_some()
    }

    pub fn close(&mut self) {
        self.at = None;
        self.rect = None;
    }

    /// Where the list was drawn on the last frame, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Draws the list while it is open. `mine` is the active profile's snippets, `global`
    /// the ones that belong to no profile, and `profile` is the active profile's name.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        mine: &[Row<'_>],
        global: &[Row<'_>],
        profile: Option<&str>,
    ) -> Option<Event> {
        let at = self.at?;
        let mut event = None;
        let font = egui::FontId::proportional(13.0);
        let small = egui::FontId::proportional(12.0);
        let measured = |words: &str, font: &egui::FontId| {
            ctx.fonts(|fonts| {
                fonts
                    .layout_no_wrap(words.to_owned(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            })
        };
        // The list is as wide as its widest row, so a name and its text are never cut into
        // each other.
        let heading = profile.unwrap_or(strings::SNIPPETS_GLOBAL);
        let mut width = measured(heading, &font).max(measured(strings::SNIPPETS_NEW, &small));
        for row in mine.iter().chain(global.iter()) {
            let row_width = measured(row.name, &font) + measured(&cut(row.text), &small);
            width = width.max(row_width);
        }
        let inner = (width + 34.0).max(MIN_WIDTH);

        let frame = egui::Frame::popup(&ctx.style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .fill(colour(theme.ui.surface_2))
            .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
        let drawn = egui::Area::new(egui::Id::new("snippet-list"))
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(at)
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(inner);
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                    let ctrl = ui.input(|input| input.modifiers.ctrl || input.modifiers.command);
                    let heading_row = |ui: &mut egui::Ui, word: &str| {
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(inner, HEADING), egui::Sense::hover());
                        ui.painter().text(
                            egui::pos2(rect.left() + PAD, rect.center().y),
                            Align2::LEFT_CENTER,
                            word,
                            small.clone(),
                            colour(theme.ui.text_muted),
                        );
                    };
                    let mut row = |ui: &mut egui::Ui, row: &Row<'_>| {
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(inner, ROW), egui::Sense::click());
                        if response.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(5),
                                colour(theme.ui.surface),
                            );
                            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                        }
                        ui.painter().text(
                            egui::pos2(rect.left() + PAD, rect.center().y),
                            Align2::LEFT_CENTER,
                            row.name,
                            font.clone(),
                            colour(theme.ui.text),
                        );
                        ui.painter().text(
                            egui::pos2(rect.right() - PAD, rect.center().y),
                            Align2::RIGHT_CENTER,
                            cut(row.text),
                            small.clone(),
                            colour(theme.ui.text_muted),
                        );
                        if response.secondary_clicked() {
                            event = Some(Event::Edit(row.index));
                        } else if response.clicked() {
                            event = Some(Event::Run {
                                index: row.index,
                                enter: ctrl,
                            });
                        }
                    };

                    if let Some(name) = profile {
                        heading_row(ui, name);
                        for snippet in mine {
                            row(ui, snippet);
                        }
                        if mine.is_empty() {
                            heading_row(ui, strings::SNIPPETS_NONE);
                        }
                        ui.add_space(4.0);
                    }
                    heading_row(ui, strings::SNIPPETS_GLOBAL);
                    if global.is_empty() {
                        heading_row(ui, strings::SNIPPETS_NONE);
                    } else {
                        for snippet in global {
                            row(ui, snippet);
                        }
                    }
                    ui.add_space(4.0);
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(inner, ROW), egui::Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(5),
                            colour(theme.ui.surface),
                        );
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    ui.painter().text(
                        egui::pos2(rect.left() + PAD, rect.center().y),
                        Align2::LEFT_CENTER,
                        strings::SNIPPETS_NEW,
                        font.clone(),
                        colour(theme.ui.accent),
                    );
                    if response.clicked() {
                        event = Some(Event::New);
                    }
                });
            });

        let rect = drawn.response.rect;
        self.rect = Some(rect);
        let pressed = ctx.input(|input| input.pointer.any_pressed());
        // A press on the tile that opened the list is not an outside press: the sidebar
        // reads it and closes the list, so a second press on the tile is a way out.
        let outside = ctx
            .input(|input| input.pointer.interact_pos())
            .is_some_and(|pos| {
                !rect.contains(pos) && !(pos.x > rect.right() && (pos.y - at.y).abs() < 30.0)
            });
        if !self.just_opened
            && (pressed && outside || ctx.input(|input| input.key_pressed(egui::Key::Escape)))
        {
            self.close();
        }
        self.just_opened = false;
        if event.is_some() {
            self.close();
        }
        event
    }
}

/// A snippet's text as one short line: the row keeps a memory of it, not the command.
fn cut(text: &str) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() > TEXT {
        one.chars().take(TEXT - 1).collect::<String>() + "…"
    } else {
        one
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
