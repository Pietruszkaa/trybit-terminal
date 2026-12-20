//! The startup notice for a session file that could not be restored.
//!
//! It names the file and the reason, starts the window fresh, and asks one question:
//! delete the file, or keep it untouched. Nothing is deleted without the answer.

use egui::{Align, Align2, Layout, Rect, Vec2};

use crate::theme::Theme;

use super::controls::{button, frame, paint};
use super::material::roles::Roles;
use super::material::type_scale;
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
        let roles = Roles::of(theme);
        let inner = area.show(ctx, |ui| {
            let frame = frame::dialog(theme).inner_margin(egui::Margin::same(PAD as i8));
            frame.show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * PAD);
                ui.label(
                    egui::RichText::new(strings::SESSION_BROKEN_TITLE)
                        .font(type_scale::Style::TitleMedium.font())
                        .color(paint::colour(roles.on_surface)),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(strings::SESSION_BROKEN_INFO)
                            .font(type_scale::Style::BodyMedium.font())
                            .color(paint::colour(roles.on_surface)),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&detail)
                            .font(type_scale::Style::BodySmall.font())
                            .color(paint::colour(roles.on_surface_variant)),
                    )
                    .wrap(),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(strings::SESSION_BROKEN_KEEP_HINT)
                            .font(type_scale::Style::BodySmall.font())
                            .color(paint::colour(roles.on_surface_variant)),
                    )
                    .wrap(),
                );
                ui.add_space(10.0);
                let mut keep_rect = None;
                let mut delete_rect = None;
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let delete = button::Button::new(strings::SESSION_BROKEN_DELETE)
                        .kind(button::Kind::Danger)
                        .show(ui, theme);
                    if delete.clicked() {
                        pick = Some(Choice::Delete);
                    }
                    delete_rect = Some(delete.rect);
                    let keep = button::Button::new(strings::SESSION_BROKEN_KEEP)
                        .kind(button::Kind::Text)
                        .show(ui, theme);
                    if keep.clicked() {
                        pick = Some(Choice::Keep);
                    }
                    keep_rect = Some(keep.rect);
                });
                if let Some(rect) = keep_rect {
                    buttons.push((rect, Choice::Keep));
                }
                if let Some(rect) = delete_rect {
                    buttons.push((rect, Choice::Delete));
                }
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
