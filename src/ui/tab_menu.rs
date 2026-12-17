//! A tab's own menu and rename field: what a right press on a tab offers.
//!
//! The menu and the small rename popup are drawn with egui in the title bar's frame.
//! They answer one [`Choice`] when a menu row or Save is pressed.

use egui::{Align2, Color32, Pos2, Rect, Stroke, Vec2};

use crate::theme::Theme;

use super::strings;
use super::title_bar::{Tab, HEIGHT};

const MIN_WIDTH: f32 = 112.0;
const ROW: f32 = 22.0;
const ROW_PAD: f32 = 10.0;
const MARGIN: f32 = 4.0;
const MENU_FONT: f32 = 13.0;
const RENAME_WIDTH: f32 = 280.0;
const RENAME_FIELD: f32 = 256.0;

/// What the tab menu or rename popup asks the window to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Give the tab this custom name, or the default name when it is `None`.
    Rename { index: usize, name: Option<String> },
    /// Pin or unpin the tab.
    Pin { index: usize, pinned: bool },
    /// Copy the tab and its split layout.
    Duplicate(usize),
}

struct OpenMenu {
    index: usize,
    at: Pos2,
    rect: Option<Rect>,
    just_opened: bool,
}

struct Rename {
    index: usize,
    text: String,
    focus: bool,
}

/// What is open over the tab bar, and where it was drawn.
#[derive(Default)]
pub struct State {
    menu: Option<OpenMenu>,
    rename: Option<Rename>,
    rows: Vec<Rect>,
}

impl State {
    /// Opens the menu for the tab at `index`, at a point in logical pixels.
    pub fn open_menu(&mut self, index: usize, at: Pos2) {
        self.menu = Some(OpenMenu {
            index,
            at,
            rect: None,
            just_opened: true,
        });
        self.rename = None;
        self.rows.clear();
    }

    /// True while the menu or the rename popup is open.
    pub fn is_open(&self) -> bool {
        self.menu.is_some() || self.rename.is_some()
    }

    /// True while the rename field has the keys.
    pub fn renaming(&self) -> bool {
        self.rename.is_some()
    }

    /// Where the tab menu was drawn on the last frame, while it is open.
    pub fn menu_rect(&self) -> Option<Rect> {
        self.menu.as_ref().and_then(|menu| menu.rect)
    }

    /// True while the rename popup is open; used by tests.
    pub fn rename_open(&self) -> bool {
        self.rename.is_some()
    }

    /// The menu's rows in the order Rename, Pin/Unpin, Duplicate, while it is drawn.
    pub fn row_rects(&self) -> &[Rect] {
        &self.rows
    }

    pub fn close(&mut self) {
        self.menu = None;
        self.rename = None;
        self.rows.clear();
    }

    /// Draws the menu and the rename popup while they are open, and answers a choice.
    pub fn show(&mut self, ctx: &egui::Context, theme: &Theme, tabs: &[Tab]) -> Option<Choice> {
        let mut chosen = self.show_menu(ctx, theme, tabs);
        if let Some(choice) = self.show_rename(ctx, theme, tabs) {
            chosen = Some(choice);
        }
        chosen
    }

    fn show_menu(&mut self, ctx: &egui::Context, theme: &Theme, tabs: &[Tab]) -> Option<Choice> {
        let menu = self.menu.as_mut()?;
        let Some(tab) = tabs.get(menu.index) else {
            self.close();
            return None;
        };
        let index = menu.index;
        let pinned = tab.pinned;
        let pin_word = if pinned {
            strings::TAB_UNPIN
        } else {
            strings::TAB_PIN
        };
        let font = egui::FontId::proportional(MENU_FONT);
        let widest = [strings::TAB_RENAME, pin_word, strings::TAB_DUPLICATE]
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
        let outer = width + 2.0 * MARGIN;
        let screen = ctx.screen_rect();
        let at = Pos2::new(
            menu.at.x.min(screen.right() - outer - 4.0).max(0.0),
            menu.at.y,
        );
        let area = egui::Area::new(egui::Id::new("tab-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let mut pick = None;
        let mut start_rename = false;
        let mut rows = Vec::new();
        let inner = area.show(ctx, |ui| {
            let frame = egui::Frame::popup(&ctx.style())
                .inner_margin(egui::Margin::same(MARGIN as i8))
                .fill(colour(theme.ui.surface_2))
                .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
            frame.show(ui, |ui| {
                ui.set_width(width);
                let mut row = |ui: &mut egui::Ui, word: &str| -> bool {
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
                        colour(theme.ui.text_muted)
                    };
                    ui.painter().text(
                        egui::pos2(rect.left() + ROW_PAD, rect.center().y),
                        Align2::LEFT_CENTER,
                        word,
                        font.clone(),
                        tint,
                    );
                    rows.push(rect);
                    response.clicked()
                };
                if row(ui, strings::TAB_RENAME) {
                    start_rename = true;
                }
                if row(ui, pin_word) {
                    pick = Some(Choice::Pin {
                        index,
                        pinned: !pinned,
                    });
                }
                if row(ui, strings::TAB_DUPLICATE) {
                    pick = Some(Choice::Duplicate(index));
                }
            });
        });
        let rect = inner.response.rect;
        if let Some(menu) = self.menu.as_mut() {
            menu.rect = Some(rect);
        }
        self.rows = rows;
        let pointer = ctx.input(|input| input.pointer.interact_pos());
        let outside = pointer.is_some_and(|pos| !rect.contains(pos));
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
        let just_opened = self.menu.as_ref().is_some_and(|menu| menu.just_opened);
        if start_rename {
            let text = if tab.custom {
                tab.title.clone()
            } else {
                String::new()
            };
            self.menu = None;
            self.rows.clear();
            self.rename = Some(Rename {
                index,
                text,
                focus: true,
            });
            ctx.request_repaint();
            return None;
        }
        if pick.is_some()
            || (!just_opened
                && (pressed && outside || ctx.input(|i| i.key_pressed(egui::Key::Escape))))
        {
            self.menu = None;
            self.rows.clear();
        }
        if let Some(menu) = self.menu.as_mut() {
            menu.just_opened = false;
        }
        pick
    }

    fn show_rename(&mut self, ctx: &egui::Context, theme: &Theme, tabs: &[Tab]) -> Option<Choice> {
        let rename = self.rename.as_mut()?;
        if rename.index >= tabs.len() {
            self.rename = None;
            return None;
        }
        let index = rename.index;
        let screen = ctx.screen_rect();
        let at = egui::pos2((screen.width() - RENAME_WIDTH).max(8.0) / 2.0, HEIGHT + 8.0);
        let area = egui::Area::new(egui::Id::new("tab-rename"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let mut save = false;
        let mut cancel = false;
        let inner = area.show(ctx, |ui| {
            let frame = egui::Frame::popup(&ctx.style())
                .inner_margin(egui::Margin::same(10))
                .fill(colour(theme.ui.surface_2))
                .stroke(Stroke::new(1.0_f32, colour(theme.ui.border)));
            frame.show(ui, |ui| {
                ui.set_width(RENAME_WIDTH - 20.0);
                ui.label(
                    egui::RichText::new(strings::TAB_RENAME_PROMPT)
                        .size(MENU_FONT)
                        .color(colour(theme.ui.text)),
                );
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut rename.text)
                        .desired_width(RENAME_FIELD - 20.0)
                        .hint_text(strings::TAB_RENAME_HINT),
                );
                if rename.focus {
                    edit.request_focus();
                    rename.focus = false;
                }
                if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    save = true;
                }
                ui.horizontal(|ui| {
                    if ui.button(strings::TAB_SAVE).clicked() {
                        save = true;
                    }
                    if ui.button(strings::TAB_CANCEL).clicked() {
                        cancel = true;
                    }
                });
            });
        });
        let _ = inner;
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            cancel = true;
        }
        if save {
            let name = rename.text.trim().to_string();
            self.rename = None;
            return Some(Choice::Rename {
                index,
                name: (!name.is_empty()).then_some(name),
            });
        }
        if cancel {
            self.rename = None;
        }
        None
    }
}

fn colour(colour: crate::colour::Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
