//! A profile's own menu: what a right press on its tile in the sidebar offers.
//!
//! It is drawn with egui, in the same frame as the title bar, and answers one [`Item`].
//! The menu lives in the shell, so the pointer reaches it the same way it reaches the
//! terminal's menu, and a press outside it closes it.

use egui::{Align2, Color32, Pos2, Rect, Stroke, Vec2};

use crate::theme::Theme;

use super::strings;

/// The narrowest the menu gets in logical points. A wider label widens it.
const MIN_WIDTH: f32 = 96.0;
/// The height of one row.
const ROW: f32 = 22.0;
/// Room left and right of a row's word.
const ROW_PAD: f32 = 10.0;
/// The frame's own margin around the rows.
const MARGIN: f32 = 4.0;

/// One choice a profile's menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// The popup opens with this profile's own values.
    Edit(usize),
    /// The profile leaves the config, and its tile leaves the rail.
    Delete(usize),
}

/// Which profile's menu is open, where, and what it drew last frame.
#[derive(Default)]
pub struct State {
    at: Option<Pos2>,
    index: Option<usize>,
    rect: Option<Rect>,
    /// The press that opened the menu must not close it.
    just_opened: bool,
}

impl State {
    /// Opens the menu for the profile at `index`, at `at`, a point in logical pixels.
    pub fn open(&mut self, index: usize, at: Pos2) {
        self.at = Some(at);
        self.index = Some(index);
        self.rect = None;
        self.just_opened = true;
    }

    pub fn is_open(&self) -> bool {
        self.at.is_some()
    }

    pub fn close(&mut self) {
        self.at = None;
        self.index = None;
        self.rect = None;
    }

    /// Where the menu was drawn on the last frame, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Draws the menu while it is open and answers the choice it was given, if any.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme) -> Option<Item> {
        let at = self.at?;
        let index = self.index?;
        let mut chosen = None;

        let font = egui::FontId::proportional(13.0);
        let widest = [strings::PROFILE_EDIT, strings::PROFILE_DELETE]
            .iter()
            .map(|label| {
                ctx.fonts(|fonts| {
                    fonts
                        .layout_no_wrap((*label).to_string(), font.clone(), Color32::WHITE)
                        .size()
                        .x
                })
            })
            .fold(0.0_f32, f32::max);
        let width = (widest + 2.0 * ROW_PAD).max(MIN_WIDTH);
        // The menu is kept inside the window, however near an edge it opens.
        let screen = ctx.screen_rect();
        let outer = width + 2.0 * MARGIN;
        let at = Pos2::new(
            at.x.min(screen.right() - outer - 4.0).max(0.0),
            at.y.min(screen.bottom() - 2.0 * ROW + outer).max(0.0),
        );
        let area = egui::Area::new(egui::Id::new("profile-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let inner = area.show(ctx, |ui| {
            let frame = egui::Frame::popup(&ctx.style())
                .inner_margin(egui::Margin::same(MARGIN as i8))
                .fill(colour(theme.ui.surface_2))
                .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
            frame.show(ui, |ui| {
                ui.set_width(width);
                let row = |ui: &mut egui::Ui, word: &str, tint: Color32| -> bool {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, ROW), egui::Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(4),
                            colour(theme.ui.surface),
                        );
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let tint = if response.hovered() {
                        colour(theme.ui.text)
                    } else {
                        tint
                    };
                    ui.painter().text(
                        egui::pos2(rect.left() + ROW_PAD, rect.center().y),
                        Align2::LEFT_CENTER,
                        word,
                        font.clone(),
                        tint,
                    );
                    response.clicked()
                };
                if row(ui, strings::PROFILE_EDIT, colour(theme.ui.text)) {
                    chosen = Some(Item::Edit(index));
                }
                if row(ui, strings::PROFILE_DELETE, colour(theme.ui.danger)) {
                    chosen = Some(Item::Delete(index));
                }
            });
        });

        let rect = inner.response.rect;
        self.rect = Some(rect);
        let pressed = ctx.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::PointerButton {
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        ..
                    }
                )
            })
        });
        let outside = ctx
            .input(|input| input.pointer.interact_pos())
            .is_some_and(|pos| !rect.contains(pos));
        if !self.just_opened
            && (pressed && outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)))
        {
            self.close();
        }
        self.just_opened = false;
        if chosen.is_some() {
            self.close();
        }
        chosen
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
