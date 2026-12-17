//! The startup notice for a session file that could not be restored.
//!
//! It names the file and the reason, starts the window fresh, and asks one question:
//! delete the file, or keep it untouched. Nothing is deleted without the answer.

use egui::{Align2, Color32, Rect, Stroke, Vec2};

use crate::theme::Theme;

use super::strings;

const WIDTH: f32 = 440.0;
const PAD: f32 = 14.0;

/// What a press in the notice asked the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Remove the broken session file.
    Delete,
    /// Leave the broken session file in place, and do not save over it on exit.
    Keep,
}

#[derive(Default)]
pub struct State {
    detail: Option<String>,
    buttons: Vec<(Rect, Choice)>,
    rect: Option<Rect>,
}

impl State {
    /// Opens the notice with the file and the reason, and lays out no buttons until the
    /// next frame draws them.
    pub fn open(&mut self, detail: impl Into<String>) {
        self.detail = Some(detail.into());
        self.buttons.clear();
        self.rect = None;
    }

    /// True while the notice waits for an answer.
    pub fn is_open(&self) -> bool {
        self.detail.is_some()
    }

    /// Where the notice was drawn on the last frame, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// The buttons in the order Keep, Delete, as they were drawn on the last frame.
    pub fn hits(&self) -> &[(Rect, Choice)] {
        &self.buttons
    }

    fn close(&mut self) {
        self.detail = None;
        self.buttons.clear();
        self.rect = None;
    }

    /// Draws the notice while it is open, and answers when one of its buttons is pressed.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme) -> Option<Choice> {
        let detail = self.detail.clone()?;
        let area = egui::Area::new(egui::Id::new("session-notice"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO);
        let mut pick = None;
        let mut buttons = Vec::new();
        let inner = area.show(ctx, |ui| {
            let frame = egui::Frame::popup(&ctx.style())
                .inner_margin(egui::Margin::same(PAD as i8))
                .fill(colour(theme.ui.surface_2))
                .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
            frame.show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * PAD);
                ui.label(
                    egui::RichText::new(strings::SESSION_BROKEN_TITLE)
                        .size(14.0)
                        .strong()
                        .color(colour(theme.ui.text)),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(strings::SESSION_BROKEN_INFO)
                            .size(12.0)
                            .color(colour(theme.ui.text)),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&detail)
                            .size(11.0)
                            .color(colour(theme.ui.text_muted)),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(strings::SESSION_BROKEN_KEEP_HINT)
                            .size(11.0)
                            .color(colour(theme.ui.text_muted)),
                    )
                    .wrap(),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let keep = ui.button(strings::SESSION_BROKEN_KEEP);
                    if keep.clicked() {
                        pick = Some(Choice::Keep);
                    }
                    buttons.push((keep.rect, Choice::Keep));
                    let delete = ui.button(strings::SESSION_BROKEN_DELETE);
                    if delete.clicked() {
                        pick = Some(Choice::Delete);
                    }
                    buttons.push((delete.rect, Choice::Delete));
                });
            });
        });
        let rect = inner.response.rect;
        if self.rect != Some(rect) {
            self.rect = Some(rect);
            ctx.request_repaint();
        }
        self.buttons = buttons;
        if let Some(choice) = pick {
            self.close();
            ctx.request_repaint();
            return Some(choice);
        }
        None
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
