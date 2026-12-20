//! The terminal's own menu: what a right press on the grid offers.
//!
//! It is drawn with egui, in the same frame as the title bar, and answers one [`Item`].
//! The menu lives in the shell, so the pointer reaches it the same way it reaches the
//! bar, and a press outside it closes it.
//!
//! Lists that open from a row sit beside the menu, never over it. When the right side
//! has no room, a list opens on the left; when the bottom has no room, it moves up.

use egui::{Align2, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::config::Profile;
use crate::mux::Side;
use crate::theme::Theme;

use super::controls::row::paint_row;
use super::controls::{frame, paint};
use super::material::roles::{self, Roles};
use super::material::type_scale;
use super::strings;

/// The narrowest the menu gets in logical points. A wider label widens it.
const MIN_WIDTH: f32 = 96.0;
/// The height of one row, and of a separator between groups.
const ROW: f32 = 22.0;
const SEPARATOR: f32 = 7.0;
/// The gap between two rows of a menu.
const GAP: f32 = 2.0;
/// Room left and right of a row's word.
const ROW_PAD: f32 = 10.0;
/// The frame's own margin around the rows.
const MARGIN: f32 = 4.0;
/// The gap between the menu and a list that opens from it.
const SUB_GAP: f32 = 2.0;
/// The room a menu keeps from the edges of the window.
const EDGE: f32 = 4.0;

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

/// Which list is open beside the main menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Submenu {
    Split,
    Profiles,
}

/// Where the menu is, and what it drew last frame.
#[derive(Default)]
pub struct State {
    at: Option<Pos2>,
    rect: Option<Rect>,
    /// The list open beside the menu, and the room it took on the last frame.
    submenu: Option<Submenu>,
    submenu_rect: Option<Rect>,
    /// The vertical place the open list started at, kept while the pointer is on it.
    submenu_top: Option<f32>,
    /// The press that opened the menu must not close it.
    just_opened: bool,
}

impl State {
    /// Opens the menu at `at`, a point in logical pixels.
    pub fn open(&mut self, at: Pos2) {
        self.at = Some(at);
        self.rect = None;
        self.submenu = None;
        self.submenu_rect = None;
        self.submenu_top = None;
        self.just_opened = true;
    }

    pub fn is_open(&self) -> bool {
        self.at.is_some()
    }

    pub fn close(&mut self) {
        self.at = None;
        self.rect = None;
        self.submenu = None;
        self.submenu_rect = None;
        self.submenu_top = None;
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
        let font = type_scale::Style::BodyMedium.font();
        let roles = Roles::of(theme);
        let tint = paint::colour(roles.on_surface);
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
        .map(|label| width_of(ctx, label, &font, tint))
        .fold(0.0_f32, f32::max);
        // The rows get the width of the widest word, plus the room its row keeps on both
        // sides. Nothing else widens the menu, so it is never wider than its words.
        let width = (widest + 2.0 * ROW_PAD).max(MIN_WIDTH);
        let outer = width + 2.0 * MARGIN;
        // The frame takes eight rows and four separators, with a small gap between them.
        let content = 8.0 * ROW + 4.0 * SEPARATOR + 11.0 * GAP;
        let outer_height = content + 2.0 * MARGIN;
        let screen = ctx.screen_rect();
        // Near the right or bottom edge, the menu moves left or up so it stays in the
        // window.
        let mut x = at.x;
        if x + outer + EDGE > screen.right() {
            x = at.x - outer;
        }
        let x = x.clamp(EDGE, (screen.right() - outer - EDGE).max(EDGE));
        let mut y = at.y;
        if y + outer_height + EDGE > screen.bottom() {
            y = screen.bottom() - outer_height - EDGE;
        }
        let y = y.clamp(0.0, (screen.height() - outer_height).max(0.0));
        let at = Pos2::new(x, y);
        let area = egui::Area::new(egui::Id::new("terminal-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at)
            .constrain_to(Rect::EVERYTHING);
        let mut split_row = None;
        let mut profile_row = None;
        let inner = area.show(ctx, |ui| {
            let frame = frame::menu(theme).inner_margin(egui::Margin::same(MARGIN as i8));
            frame.show(ui, |ui| {
                ui.set_width(width);
                let (content_rect, _) =
                    ui.allocate_exact_size(Vec2::new(width, content), Sense::hover());
                let painter = ui.painter().clone();
                let mut y = content_rect.top();
                let mut index = 0usize;
                macro_rules! take {
                    ($ui:expr, $word:expr, $on:expr) => {
                        draw_row(
                            $ui,
                            theme,
                            &roles,
                            &font,
                            &painter,
                            content_rect.left(),
                            width,
                            &mut y,
                            &mut index,
                            $word,
                            $on,
                        )
                    };
                }
                if take!(ui, strings::MENU_COPY, can_copy).0 {
                    chosen = Some(Item::Copy);
                }
                if take!(ui, strings::MENU_PASTE, true).0 {
                    chosen = Some(Item::Paste);
                }
                draw_separator(ui, &roles, content_rect.left(), width, &mut y, &mut index);
                if take!(ui, strings::MENU_COPY_PATH, true).0 {
                    chosen = Some(Item::CopyPath);
                }
                if take!(ui, strings::MENU_EXPORT, true).0 {
                    chosen = Some(Item::Export);
                }
                draw_separator(ui, &roles, content_rect.left(), width, &mut y, &mut index);
                split_row = Some(take!(ui, strings::MENU_SPLIT, true).1);
                draw_separator(ui, &roles, content_rect.left(), width, &mut y, &mut index);
                if take!(ui, strings::MENU_NEW_TERMINAL, true).0 {
                    chosen = Some(Item::NewTerminal);
                }
                if profiles.is_empty() {
                    let _ = take!(ui, strings::MENU_NEW_PROFILE, false);
                } else {
                    profile_row = Some(take!(ui, strings::MENU_NEW_PROFILE, true).1);
                }
                draw_separator(ui, &roles, content_rect.left(), width, &mut y, &mut index);
                if take!(ui, strings::MENU_CLOSE_TERMINAL, true).0 {
                    chosen = Some(Item::Close);
                }
            });
        });

        let rect = inner.response.rect;
        self.rect = Some(rect);

        // A list opens while the pointer is on its row, and stays while the pointer is
        // on the list it opened. Moving to another row folds it away.
        let pointer = ctx.input(|input| input.pointer.interact_pos());
        let trigger = pointer.and_then(|pos| {
            split_row
                .filter(|row| row.contains(pos))
                .map(|row| (Submenu::Split, row))
                .or_else(|| {
                    profile_row
                        .filter(|row| row.contains(pos))
                        .map(|row| (Submenu::Profiles, row))
                })
        });
        if let Some((kind, trigger)) = trigger {
            self.submenu = Some(kind);
            self.submenu_top = Some(trigger.top());
            self.draw_submenu(ctx, theme, menu, kind, screen, &mut chosen);
        } else if self.submenu.is_some()
            && pointer.is_some_and(|pos| {
                self.submenu_rect
                    .is_some_and(|area| area.expand(4.0).contains(pos))
            })
        {
            self.draw_submenu(
                ctx,
                theme,
                menu,
                self.submenu.unwrap_or(Submenu::Split),
                screen,
                &mut chosen,
            );
        } else {
            self.submenu = None;
            self.submenu_rect = None;
            self.submenu_top = None;
        }

        let submenu_rect = self.submenu_rect;
        let outside = pointer.is_some_and(|pos| {
            !rect.contains(pos) && !submenu_rect.is_some_and(|area| area.contains(pos))
        });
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

    /// Draws the list beside the menu, on the right when it fits and on the left when it
    /// does not. The list stays inside the window, moving up when its bottom would pass
    /// the bottom edge.
    fn draw_submenu(
        &mut self,
        ctx: &egui::Context,
        theme: &Theme,
        menu: &Menu<'_>,
        kind: Submenu,
        screen: Rect,
        chosen: &mut Option<Item>,
    ) {
        let font = type_scale::Style::BodyMedium.font();
        let roles = Roles::of(theme);
        let tint = paint::colour(roles.on_surface);
        let labels: Vec<String> = match kind {
            Submenu::Split => [
                strings::MENU_SPLIT_RIGHT,
                strings::MENU_SPLIT_LEFT,
                strings::MENU_SPLIT_UP,
                strings::MENU_SPLIT_DOWN,
            ]
            .iter()
            .map(|label| (*label).to_string())
            .collect(),
            Submenu::Profiles => menu
                .profiles
                .iter()
                .map(|profile| profile.name.clone())
                .collect(),
        };
        if labels.is_empty() {
            self.submenu = None;
            self.submenu_rect = None;
            self.submenu_top = None;
            return;
        }
        let widest = labels
            .iter()
            .map(|label| width_of(ctx, label, &font, tint))
            .fold(0.0_f32, f32::max);
        let width = (widest + 2.0 * ROW_PAD).max(MIN_WIDTH);
        let outer = width + 2.0 * MARGIN;
        let count = labels.len() as f32;
        let content = count * ROW + (count - 1.0) * GAP;
        let outer_height = content + 2.0 * MARGIN;
        let base = self.rect.unwrap_or(screen);
        let mut x = base.right() + SUB_GAP;
        if x + outer + EDGE > screen.right() {
            x = base.left() - outer - SUB_GAP;
        }
        let x = x.clamp(EDGE, (screen.right() - outer - EDGE).max(EDGE));
        let mut y = self.submenu_top.unwrap_or(base.top());
        if y + outer_height + EDGE > screen.bottom() {
            y = screen.bottom() - outer_height - EDGE;
        }
        let y = y.clamp(0.0, (screen.height() - outer_height).max(0.0));
        let area = egui::Area::new(egui::Id::new("terminal-menu-submenu"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(x, y))
            .constrain_to(Rect::EVERYTHING);
        let mut picked = None;
        let inner = area.show(ctx, |ui| {
            let frame = frame::menu(theme).inner_margin(egui::Margin::same(MARGIN as i8));
            frame.show(ui, |ui| {
                ui.set_width(width);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, content), Sense::hover());
                let painter = ui.painter();
                for (index, label) in labels.iter().enumerate() {
                    let row = Rect::from_min_size(
                        egui::pos2(rect.left(), rect.top() + index as f32 * (ROW + GAP)),
                        Vec2::new(width, ROW),
                    );
                    let response = ui.interact(
                        row,
                        ui.id().with(("terminal-submenu-row", index)),
                        Sense::click(),
                    );
                    let response = paint::hand(response, true);
                    if response.hovered() {
                        paint_row(painter, theme, row, false, true);
                    }
                    painter.text(
                        egui::pos2(row.left() + ROW_PAD, row.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        font.clone(),
                        paint::colour(if response.hovered() {
                            roles.on_surface
                        } else {
                            roles.on_surface_variant
                        }),
                    );
                    if response.clicked() {
                        picked = match kind {
                            Submenu::Split => [Side::Right, Side::Left, Side::Up, Side::Down]
                                .get(index)
                                .copied()
                                .map(Item::Split),
                            Submenu::Profiles => Some(Item::NewProfile(index)),
                        };
                    }
                }
            });
        });
        self.submenu_rect = Some(inner.response.rect);
        if picked.is_some() {
            *chosen = picked;
        }
    }
}

/// Draws one row of a menu at the current vertical place and moves that place down.
#[allow(clippy::too_many_arguments)]
fn draw_row(
    ui: &mut Ui,
    theme: &Theme,
    roles: &Roles,
    font: &FontId,
    painter: &Painter,
    left: f32,
    width: f32,
    y: &mut f32,
    index: &mut usize,
    word: &str,
    on: bool,
) -> (bool, Rect) {
    let rect = Rect::from_min_size(egui::pos2(left, *y), Vec2::new(width, ROW));
    let response = ui.interact(
        rect,
        ui.id().with(("terminal-menu-row", *index)),
        if on { Sense::click() } else { Sense::hover() },
    );
    if on && response.hovered() {
        paint_row(painter, theme, rect, false, true);
    }
    let tint = if on {
        roles.on_surface
    } else {
        roles::disabled_content(roles.surface_container_high, roles.on_surface)
    };
    painter.text(
        egui::pos2(rect.left() + ROW_PAD, rect.center().y),
        Align2::LEFT_CENTER,
        word,
        font.clone(),
        paint::colour(tint),
    );
    *y += ROW + GAP;
    *index += 1;
    (on && response.clicked(), rect)
}

/// Draws the line between two groups and moves the vertical place past it.
fn draw_separator(
    ui: &mut Ui,
    roles: &Roles,
    left: f32,
    width: f32,
    y: &mut f32,
    index: &mut usize,
) {
    let line = Rect::from_min_size(egui::pos2(left, *y + 3.0), Vec2::new(width, 1.0));
    ui.painter().hline(
        line.x_range(),
        line.center().y,
        Stroke::new(1.0_f32, paint::colour(roles.outline)),
    );
    *y += SEPARATOR + GAP;
    *index += 1;
}

/// The width of one word in the menu font.
fn width_of(ctx: &egui::Context, label: &str, font: &FontId, tint: egui::Color32) -> f32 {
    ctx.fonts(|fonts| {
        fonts
            .layout_no_wrap(label.to_string(), font.clone(), tint)
            .size()
            .x
    })
}
