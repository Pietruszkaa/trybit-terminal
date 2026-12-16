//! The terminal's own menu: what a right press on the grid offers.
//!
//! It is drawn with egui, in the same frame as the title bar, and answers one [`Item`].
//! The menu lives in the shell, so the pointer reaches it the same way it reaches the
//! bar, and a press outside it closes it.

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2};

use crate::config::Profile;
use crate::mux::Side;
use crate::theme::Theme;

use super::strings;

/// The narrowest the menu gets in logical points. A wider label widens it.
const MIN_WIDTH: f32 = 96.0;
/// The height of one row, and of the space two separators keep apart.
const ROW: f32 = 22.0;
/// Room left and right of a row's word.
const ROW_PAD: f32 = 10.0;
/// The frame's own margin around the rows.
const MARGIN: f32 = 4.0;

/// One choice the menu offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// The selected text goes to the clipboard.
    Copy,
    /// The clipboard's text goes to the program.
    Paste,
    /// The directory the program is working in goes to the clipboard.
    CopyPath,
    /// The visible screen goes to a file.
    Export,
    /// The focused terminal is split, and the new pane sits on `side` of it.
    Split(Side),
    /// A new tab in the configured shell.
    NewTerminal,
    /// A new tab in the profile at this place in the config's list.
    NewProfile(usize),
    /// The focused terminal closes.
    Close,
}

/// What the menu needs to know to draw itself: whether there is a selection to copy,
/// and which profiles the config names.
pub struct Menu<'a> {
    pub can_copy: bool,
    pub profiles: &'a [Profile],
}

/// Where the menu is, and what it drew last frame.
#[derive(Default)]
pub struct State {
    at: Option<Pos2>,
    rect: Option<Rect>,
    /// The press that opened the menu must not close it.
    just_opened: bool,
}

impl State {
    /// Opens the menu at `at`, a point in logical pixels.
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

    /// Where the menu was drawn on the last frame, while it is open.
    pub fn rect(&self) -> Option<Rect> {
        self.rect
    }

    /// Draws the menu while it is open and answers the choice it was given, if any.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, menu: &Menu<'_>) -> Option<Item> {
        let at = self.at?;
        let can_copy = menu.can_copy;
        let profiles = menu.profiles;
        let mut chosen = None;

        // The menu is as wide as its widest label: a menu wider than its words looks
        // like an empty frame.
        let font = egui::FontId::proportional(13.0);
        let widest = [
            strings::MENU_COPY,
            strings::MENU_PASTE,
            strings::MENU_COPY_PATH,
            strings::MENU_EXPORT,
            strings::MENU_SPLIT,
            strings::MENU_NEW_TERMINAL,
            strings::MENU_NEW_PROFILE,
            strings::MENU_CLOSE_TERMINAL,
        ]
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
        // The rows get the width of the widest word, plus the room its row keeps on both
        // sides. Nothing else widens the menu, so it is never wider than its words.
        let width = (widest + 2.0 * ROW_PAD).max(MIN_WIDTH);
        let outer = width + 2.0 * MARGIN;
        // The menu is kept inside the window, however near its right edge it opens.
        let screen = ctx.screen_rect();
        let at = Pos2::new(at.x.min(screen.right() - outer - 4.0).max(0.0), at.y);
        let area = egui::Area::new(egui::Id::new("terminal-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let inner = area.show(ctx, |ui| {
            let frame = egui::Frame::popup(&ctx.style())
                .inner_margin(egui::Margin::same(MARGIN as i8))
                .fill(colour(theme.ui.surface_2))
                .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
            frame.show(ui, |ui| {
                ui.set_width(width);
                ui.spacing_mut().button_padding = Vec2::new(ROW_PAD, 4.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                let row = |ui: &mut egui::Ui, word: &str, on: bool| -> bool {
                    let (rect, response) = ui.allocate_exact_size(
                        Vec2::new(width, ROW),
                        if on { Sense::click() } else { Sense::hover() },
                    );
                    if on && response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(4),
                            colour(theme.ui.surface),
                        );
                    }
                    let tint = if on {
                        colour(theme.ui.text)
                    } else {
                        colour(theme.ui.text_muted)
                    };
                    ui.painter().text(
                        egui::pos2(rect.left() + ROW_PAD, rect.center().y),
                        Align2::LEFT_CENTER,
                        word,
                        font.clone(),
                        tint,
                    );
                    on && response.clicked()
                };
                if row(ui, strings::MENU_COPY, can_copy) {
                    chosen = Some(Item::Copy);
                }
                if row(ui, strings::MENU_PASTE, true) {
                    chosen = Some(Item::Paste);
                }
                separator(ui, theme);
                if row(ui, strings::MENU_COPY_PATH, true) {
                    chosen = Some(Item::CopyPath);
                }
                if row(ui, strings::MENU_EXPORT, true) {
                    chosen = Some(Item::Export);
                }
                separator(ui, theme);
                let mut split = None;
                ui.menu_button(strings::MENU_SPLIT, |ui| {
                    for (side, word) in [
                        (Side::Right, strings::MENU_SPLIT_RIGHT),
                        (Side::Left, strings::MENU_SPLIT_LEFT),
                        (Side::Up, strings::MENU_SPLIT_UP),
                        (Side::Down, strings::MENU_SPLIT_DOWN),
                    ] {
                        if ui.button(word).clicked() {
                            split = Some(side);
                        }
                    }
                });
                if let Some(side) = split {
                    chosen = Some(Item::Split(side));
                }
                separator(ui, theme);
                if row(ui, strings::MENU_NEW_TERMINAL, true) {
                    chosen = Some(Item::NewTerminal);
                }
                // A profile is the command the config names for it, listed under this one.
                if profiles.is_empty() {
                    row(ui, strings::MENU_NEW_PROFILE, false);
                } else {
                    let mut pick = None;
                    ui.menu_button(strings::MENU_NEW_PROFILE, |ui| {
                        for (index, profile) in profiles.iter().enumerate() {
                            if ui.button(&profile.name).clicked() {
                                pick = Some(index);
                            }
                        }
                    });
                    if let Some(index) = pick {
                        chosen = Some(Item::NewProfile(index));
                    }
                }
                separator(ui, theme);
                if row(ui, strings::MENU_CLOSE_TERMINAL, true) {
                    chosen = Some(Item::Close);
                }
            });
        });

        let rect = inner.response.rect;
        self.rect = Some(rect);
        let outside = ctx
            .input(|input| input.pointer.interact_pos())
            .is_some_and(|pos| !rect.contains(pos));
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
        if !self.just_opened && pressed && outside {
            self.close();
        }
        self.just_opened = false;
        if chosen.is_some() {
            self.close();
        }
        chosen
    }
}

/// A line between two groups of rows.
fn separator(ui: &mut egui::Ui, theme: &Theme) {
    ui.add_space(3.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        Stroke::new(1.0_f32, colour(theme.ui.border)),
    );
    ui.add_space(3.0);
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
