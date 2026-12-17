//! The snippet group palette: one filtered list of the snippets that run in the active
//! profile, opened by the snippet-group chord.
//!
//! It is drawn like the command palette: a search field, then the matching snippets with
//! their text. Enter or a press on a row types the snippet into the focused pane.

use egui::{Align2, Color32, Key, Modifiers, Rect, Sense, Stroke, Vec2};

use crate::theme::Theme;

use super::snippet_list::Row;
use super::strings;

const WIDTH: f32 = 560.0;
const FIELD: f32 = 32.0;
const ROW: f32 = 28.0;
const PAD: f32 = 10.0;
const ROWS: usize = 10;
const GAP: f32 = 2.0;
const MARGIN: f32 = 6.0;
const TOP: f32 = 72.0;

/// Whether the palette is out, what is typed in it, and what it drew last frame.
#[derive(Default)]
pub struct State {
    open: bool,
    query: String,
    selected: usize,
    scroll: usize,
    scroll_acc: f32,
    focus: bool,
    rect: Option<Rect>,
}

impl State {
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

    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Draws the palette while it is out and answers the config index of the snippet it
    /// was told to run, if any.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, rows: &[Row<'_>]) -> Option<usize> {
        if !self.open {
            return None;
        }
        let down = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowDown));
        let up = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::ArrowUp));
        let enter = ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
            self.close();
            return None;
        }
        let shown = ranked(rows, &self.query);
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
            let index = shown.get(self.selected).map(|row| row.index);
            self.close();
            return index;
        }

        let font = egui::FontId::proportional(14.0);
        let small = egui::FontId::proportional(12.0);
        let frame = egui::Frame::popup(&ctx.style())
            .inner_margin(egui::Margin::same(MARGIN as i8))
            .fill(colour(theme.ui.surface))
            .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
        let mut chosen = None;
        let output = egui::Area::new(egui::Id::new("snippet-palette"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, TOP))
            .show(ctx, |ui| {
                frame.show(ui, |ui| {
                    ui.set_width(WIDTH);
                    let before = self.query.clone();
                    let response = ui.add_sized(
                        Vec2::new(WIDTH, FIELD),
                        egui::TextEdit::singleline(&mut self.query)
                            .id(egui::Id::new("snippet-palette-query"))
                            .hint_text(strings::SNIPPET_GROUP_TITLE),
                    );
                    if self.focus {
                        response.request_focus();
                        self.focus = false;
                    }
                    if self.query != before {
                        self.selected = 0;
                        self.scroll = 0;
                        self.scroll_acc = 0.0;
                    }
                    ui.add_space(4.0);
                    let shown = ranked(rows, &self.query);
                    if shown.is_empty() {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(strings::SNIPPET_GROUP_NONE)
                                .size(13.0)
                                .color(colour(theme.ui.text_muted)),
                        );
                        ui.add_space(6.0);
                    } else {
                        if self.selected >= shown.len() {
                            self.selected = shown.len() - 1;
                        }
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
                        for (offset, row) in
                            shown[self.scroll..self.scroll + visible].iter().enumerate()
                        {
                            let index = self.scroll + offset;
                            let rect = Rect::from_min_size(
                                egui::pos2(outer.left(), y),
                                Vec2::new(WIDTH, ROW),
                            );
                            let response = ui.interact(
                                rect,
                                egui::Id::new(("snippet-palette-row", index)),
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
                                row.name,
                                font.clone(),
                                colour(ink),
                            );
                            ui.painter().text(
                                egui::pos2(rect.right() - PAD, rect.center().y),
                                Align2::RIGHT_CENTER,
                                cut(row.text),
                                small.clone(),
                                colour(if selected {
                                    theme.ui.accent_contrast
                                } else {
                                    theme.ui.text_muted
                                }),
                            );
                            if response.clicked() {
                                chosen = Some(row.index);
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

fn ranked<'a>(rows: &'a [Row<'a>], query: &str) -> Vec<&'a Row<'a>> {
    let mut scored: Vec<(i32, &Row<'_>)> = rows
        .iter()
        .filter_map(|row| {
            let name = crate::profile::score(row.name, query);
            let text = crate::profile::score(row.text, query);
            match (name, text) {
                (Some(a), Some(b)) => Some((a.max(b), row)),
                (a, b) => a.or(b).map(|score| (score, row)),
            }
        })
        .collect();
    scored.sort_by_key(|a| std::cmp::Reverse(a.0));
    scored.into_iter().map(|(_, row)| row).collect()
}

fn cut(text: &str) -> String {
    let mut out: String = text.chars().take(34).collect();
    if text.chars().count() > 34 {
        out.push('…');
    }
    out
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
