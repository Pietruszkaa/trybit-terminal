//! The bar's own window menu and the tab menu it opens on a right press.

use egui::{Align2, Sense, Vec2};

use crate::theme::Theme;
use crate::ui::controls::row::paint_row;
use crate::ui::controls::{frame, paint};
use crate::ui::material::roles::Roles;
use crate::ui::material::type_scale;
use crate::ui::tab_menu;

use super::{Action, Bar, Tab, HEIGHT};

/// Room beside a word in the menu a right press on the bar opens.
const MENU_PAD: f32 = 10.0;
/// The height of one menu row.
const MENU_ROW: f32 = 22.0;

/// Opens and draws the bar's right-press menu, then the tab menu, and answers what a
/// press in either did.
pub(super) fn show(
    ctx: &egui::Context,
    theme: &Theme,
    tabs: &[Tab],
    bar: &mut Bar,
    pointer: Option<egui::Pos2>,
    right_press: bool,
    action: Option<Action>,
) -> Option<Action> {
    let mut action = action;

    // The menu: a right press on the bar itself opens it, as a title bar's does. It is
    // drawn last, in front of everything, and the press that opened it never closes it.
    let mut just_opened = false;
    // The menu is as wide as its widest word, so it never looks like an empty frame.
    let menu_words = [
        crate::ui::strings::MENU_NEW_TAB,
        crate::ui::strings::MENU_MINIMIZE,
        crate::ui::strings::MENU_MAXIMIZE,
        crate::ui::strings::MENU_CLOSE,
    ];
    let menu_font = type_scale::Style::BodyMedium.font();
    let roles = Roles::of(theme);
    let ink = paint::colour(roles.on_surface);
    let menu_width = menu_words
        .iter()
        .map(|word| {
            ctx.fonts(|fonts| {
                fonts
                    .layout_no_wrap((*word).to_string(), menu_font.clone(), ink)
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max)
        + 2.0 * MENU_PAD;
    if right_press {
        if let Some(pos) = pointer {
            // A right press on a tab or a button belongs to that widget, not to the bar.
            if pos.y <= HEIGHT && bar.hit(pos).is_none() {
                if bar.system_menu {
                    if action.is_none() {
                        action = Some(Action::ShowMenu {
                            x: pos.x.round() as i32,
                            y: pos.y.round() as i32,
                        });
                    }
                } else {
                    // The menu is kept inside the window, however near its right edge it
                    // opens.
                    let room = ctx.screen_rect().right() - menu_width - 4.0;
                    bar.menu = Some(egui::pos2(pos.x.min(room).max(0.0), pos.y));
                    bar.tab_menu.close();
                    just_opened = true;
                }
            }
        }
    }
    let mut from_menu = None;
    if let Some(at) = bar.menu {
        let area = egui::Area::new(egui::Id::new("title-bar-menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let inner = area.show(ctx, |ui| {
            let frame = frame::menu(theme).inner_margin(egui::Margin::same(4));
            frame.show(ui, |ui| {
                ui.set_width(menu_width);
                ui.spacing_mut().item_spacing.y = 2.0;
                for (word, wanted) in [
                    (crate::ui::strings::MENU_NEW_TAB, Action::NewTab),
                    (crate::ui::strings::MENU_MINIMIZE, Action::Minimize),
                    (crate::ui::strings::MENU_MAXIMIZE, Action::Maximize),
                    (crate::ui::strings::MENU_CLOSE, Action::CloseWindow),
                ] {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(menu_width, MENU_ROW), Sense::click());
                    let response = paint::hand(response, true);
                    if response.hovered() {
                        paint_row(ui.painter(), theme, rect, false, true);
                    }
                    ui.painter().text(
                        egui::pos2(rect.left() + MENU_PAD, rect.center().y),
                        Align2::LEFT_CENTER,
                        word,
                        menu_font.clone(),
                        ink,
                    );
                    if response.clicked() {
                        from_menu = Some(wanted);
                    }
                }
            });
        });
        let rect = inner.response.rect;
        bar.menu_rect = Some(rect);
        let outside = pointer.is_some_and(|pos| !rect.contains(pos));
        let left_press = ctx.input(|input| {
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
        let dismissed = !just_opened && left_press && outside;
        if from_menu.is_some() || dismissed {
            bar.menu = None;
            bar.menu_rect = None;
        }
    }

    if let Some(choice) = bar.tab_menu.show(ctx, theme, tabs) {
        action = Some(match choice {
            tab_menu::Choice::Rename { index, name } => Action::RenameTab { index, name },
            tab_menu::Choice::Pin { index, pinned } => Action::PinTab { index, pinned },
            tab_menu::Choice::Duplicate(index) => Action::DuplicateTab(index),
        });
    }

    from_menu.or(action)
}
