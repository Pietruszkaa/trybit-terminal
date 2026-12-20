//! The tabs: their labels, cross, pin icon, hover and drag reorder.

use egui::{Align2, Rect, Sense, Stroke, Vec2};

use crate::theme::Theme;
use crate::ui::controls::{button, paint, Look};
use crate::ui::icons::Icon;
use crate::ui::material::roles::{self, Roles, State};
use crate::ui::material::{shape, type_scale};
use crate::ui::strings;

use super::strip::{self, Placement, INSET, TAB_CORNERS};
use super::{Action, Bar, Drawn, Tab, HEIGHT};

/// Left of a tab's label.
const TAB_PAD: f32 = 10.0;
/// Room for the close button on the active tab.
const CLOSE: f32 = 26.0;
/// The side of the pin icon that takes the place of a pinned tab's cross.
const PIN_ICON: f32 = 12.0;
/// How far a tab's cross sits from the tab's right edge: it is centered in the corner of
/// the tab, not pinned to its edge.
const CROSS_INSET: f32 = 5.0;
/// The close button rounds all four corners, unlike the tab it sits on.
const CROSS_CORNERS: egui::CornerRadius = shape::radius(shape::SMALL);

/// The slot a dragged tab would take from the centre of its floating rect.
/// A tab stays inside its pinned or unpinned group, whichever it belongs to.
fn target_slot(
    center_x: f32,
    from: usize,
    tabs: &[Tab],
    base_left: f32,
    width: f32,
    pitch: f32,
) -> usize {
    if tabs.is_empty() || pitch <= 0.0 || from >= tabs.len() {
        return from.min(tabs.len().saturating_sub(1));
    }
    let raw = ((center_x - (base_left + width / 2.0)) / pitch).round();
    let raw = raw.clamp(0.0, (tabs.len() - 1) as f32) as usize;
    let pinned = tabs.iter().take_while(|tab| tab.pinned).count();
    let (low, high) = if tabs[from].pinned {
        (0, pinned.saturating_sub(1))
    } else {
        (pinned, tabs.len() - 1)
    };
    raw.clamp(low, high)
}

/// Draws the tabs for one frame, and answers what a press on them did.
pub(super) fn show(
    ctx: &egui::Context,
    ui: &egui::Ui,
    theme: &Theme,
    tabs: &[Tab],
    bar: &mut Bar,
    at: Placement,
) -> Option<Action> {
    let (layout, mut action) = strip::show(ui, theme, tabs, bar, at);
    let strip::Strip {
        full,
        strip,
        tab_area,
        controls,
        width,
        base_left,
        pitch,
        pointer,
        right_at,
    } = layout;
    let roles = Roles::of(theme);
    let font = type_scale::Style::LabelLarge.font();

    // A drag carries the tab with the pointer. The strip's edges hold it in: the
    // logo or the window border on the left, the window buttons on the right.
    let mut dragging = bar.drag;
    if let Some(from) = dragging {
        if from >= tabs.len() {
            bar.drag = None;
            bar.drop_at = None;
            dragging = None;
        }
    }
    // The dragged tab floats at the pointer. Once its centre passes into another
    // slot, that slot becomes the target and the tabs between move one place out
    // of the way.
    let target = if let Some(from) = dragging {
        let (to, left) = if let Some(pos) = pointer {
            let min_left = strip.left();
            let max_left = (controls.left() - width).max(min_left);
            let left = (pos.x - bar.drag_grab).clamp(min_left, max_left);
            let to = target_slot(left + width / 2.0, from, tabs, base_left, width, pitch);
            (to, left)
        } else {
            let to = bar.drop_at.unwrap_or(from).min(tabs.len() - 1);
            let left = base_left + to as f32 * pitch;
            (to, left)
        };
        bar.drop_at = Some(to);
        Some((from, to, left))
    } else {
        bar.drop_at = None;
        None
    };
    let drag_clip = Rect::from_min_max(
        egui::pos2(strip.left(), full.top()),
        egui::pos2(controls.left(), full.bottom()),
    );

    let mut open_tab_menu = None;
    let mut drag_stopped = false;
    let mut drawn: Vec<Option<Drawn>> = (0..tabs.len()).map(|_| None).collect();
    // The dragged tab is drawn last, over the tabs that moved out of its way.
    let order = (0..tabs.len())
        .filter(|&index| Some(index) != dragging)
        .chain(dragging.filter(|&index| index < tabs.len()));
    for index in order {
        let tab = &tabs[index];
        let title = if tab.title.is_empty() {
            strings::FALLBACK_TITLE
        } else {
            &tab.title
        };
        let number = if bar.tab_numbers {
            format!("{}{}", index + 1, strings::TAB_NUMBER)
        } else {
            String::new()
        };
        let name = format!("{number}{title}");
        let is_dragged = Some(index) == dragging;
        let rect = if let Some((_, _, left)) = target.filter(|(from, _, _)| *from == index) {
            Rect::from_min_size(
                egui::pos2(left, full.top() + INSET),
                Vec2::new(width, HEIGHT - INSET),
            )
        } else {
            let slot = match target {
                Some((from, to, _)) if from < to && index > from && index <= to => index - 1,
                Some((from, to, _)) if from > to && index >= to && index < from => index + 1,
                _ => index,
            };
            let left = base_left + slot as f32 * pitch;
            Rect::from_min_size(
                egui::pos2(left, full.top() + INSET),
                Vec2::new(width, HEIGHT - INSET),
            )
        };
        if !is_dragged && !rect.intersects(tab_area) {
            continue;
        }
        let painter = ui
            .painter()
            .with_clip_rect(if is_dragged { drag_clip } else { tab_area });
        let hovered = is_dragged || (dragging.is_none() && ui.rect_contains_pointer(rect));
        // The cross belongs to the tab under the pointer, and to the active one:
        // a tab the pointer is not on keeps its whole width for its name. A
        // pinned tab never shows a cross. The label makes room for the cross
        // only when there is room for both.
        let closable = !tab.pinned && (hovered || tab.active) && width >= TAB_PAD * 2.0 + CLOSE;
        // A pinned tab keeps its pin icon in the same corner where a cross sits.
        let keeps_corner = tab.pinned || closable;
        // The cross owns its corner: the tab's own press area stops before it, so
        // a press on the cross closes the tab at once instead of choosing the tab
        // and needing a second press.
        let press = if closable {
            Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right() - (CLOSE + CROSS_INSET), rect.bottom()),
            )
        } else {
            rect
        };
        let response = paint::hand(
            ui.interact(press, ui.id().with(("tab", index)), Sense::click_and_drag()),
            true,
        );
        if bar.drag.is_none() && (response.drag_started() || response.dragged()) {
            bar.drag = Some(index);
            bar.drop_at = Some(index);
            bar.drag_grab = pointer
                .map(|pos| (pos.x - rect.left()).clamp(0.0, width))
                .unwrap_or(width / 2.0);
            ctx.request_repaint();
        }
        if response.drag_stopped() {
            drag_stopped = true;
        }
        if right_at.is_some_and(|pos| rect.contains(pos)) {
            open_tab_menu = right_at.map(|pos| (index, pos));
        }
        // The pointer gives the look, but a tab keeps no focus state: a click picks it,
        // and the next frame shows the bar with the new active tab.
        let mut look = Look::of(&response, true);
        if look.state == State::Focused {
            look.state = if hovered {
                State::Hovered
            } else {
                State::Enabled
            };
        }
        let state = if is_dragged {
            State::Dragged
        } else {
            look.state
        };
        let (fill, text) = if tab.active {
            (
                paint::colour(roles::state_layer(roles.primary, roles.on_primary, state)),
                paint::colour(roles.on_primary),
            )
        } else {
            let ink = match state {
                State::Enabled => roles.on_surface_variant,
                _ => roles.on_surface,
            };
            (
                paint::colour(roles::state_layer(
                    roles.surface_container,
                    roles.on_surface,
                    state,
                )),
                paint::colour(ink),
            )
        };
        painter.rect_filled(rect, TAB_CORNERS, fill);
        if is_dragged {
            painter.rect_stroke(
                rect,
                TAB_CORNERS,
                Stroke::new(1.0_f32, paint::colour(roles.outline)),
                egui::StrokeKind::Inside,
            );
        }
        // The text may be longer than a narrow tab: it is cut at the tab's edge.
        let text_rect = Rect::from_min_max(
            egui::pos2(rect.left() + TAB_PAD, rect.top()),
            egui::pos2(
                rect.right()
                    - if keeps_corner {
                        CLOSE + CROSS_INSET
                    } else {
                        TAB_PAD
                    },
                rect.bottom(),
            ),
        );
        // The number and colon stand at the start, then the title. A pinned tab keeps
        // its pin in the corner instead of the cross.
        let number_width = ctx.fonts(|fonts| {
            fonts
                .layout_no_wrap(number.clone(), font.clone(), text)
                .size()
                .x
        });
        let clipped = painter.with_clip_rect(text_rect);
        clipped.text(
            egui::pos2(text_rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            &number,
            font.clone(),
            text,
        );
        let title_x = text_rect.left() + number_width;
        if title_x < text_rect.right() {
            clipped
                .with_clip_rect(Rect::from_min_max(
                    egui::pos2(title_x, text_rect.top()),
                    text_rect.max,
                ))
                .text(
                    egui::pos2(title_x, rect.center().y),
                    Align2::LEFT_CENTER,
                    title,
                    font.clone(),
                    text,
                );
        }
        let mut pin_rect = None;
        if tab.pinned {
            let pin = Rect::from_center_size(
                egui::pos2(rect.right() - CROSS_INSET - CLOSE / 2.0, rect.center().y),
                Vec2::splat(PIN_ICON),
            );
            painter.extend(Icon::Pin.shapes(pin, text));
            pin_rect = Some(pin);
        }
        if closable {
            let cross = Rect::from_center_size(
                egui::pos2(rect.right() - CROSS_INSET - CLOSE / 2.0, rect.center().y),
                Vec2::splat(CLOSE),
            );
            let close = paint::hand(
                ui.interact(cross, ui.id().with(("close", index)), paint::sense(true)),
                true,
            );
            let close_look = Look::of(&close, true);
            // The cross turns into the error colour under the pointer.
            let (fill, content) = button::icon_colours(theme, true, false, close_look);
            let ink = match fill {
                Some(fill) => {
                    painter.rect_filled(cross.shrink(1.0), CROSS_CORNERS, paint::colour(fill));
                    paint::colour(content)
                }
                None => text,
            };
            painter.text(
                cross.center(),
                Align2::CENTER_CENTER,
                strings::CLOSE_TAB.to_string(),
                type_scale::Style::TitleMedium.font(),
                ink,
            );
            if close.has_focus() {
                paint::focus_ring(&painter, cross, CROSS_CORNERS, theme);
            }
            bar.hits.push((cross, Action::CloseTab(index)));
            if close.clicked() {
                action = Some(Action::CloseTab(index));
            }
        }
        drawn[index] = Some(Drawn {
            rect,
            label: name,
            fill,
            text,
            hovered,
            active: tab.active,
            pinned: tab.pinned,
            pin: pin_rect,
            closable,
        });
        bar.hits.push((press, Action::FocusTab(index)));
        if response.clicked() && action.is_none() {
            action = Some(Action::FocusTab(index));
        }
    }
    bar.tabs.extend(drawn.into_iter().flatten());

    if let Some((index, pos)) = open_tab_menu {
        bar.tab_menu.open_menu(index, pos);
        bar.menu = None;
        bar.menu_rect = None;
        ctx.request_repaint();
    }
    if let Some(from) = bar.drag {
        let released = drag_stopped || !ui.input(|input| input.pointer.primary_down());
        if released {
            let to = if let Some(pos) = pointer {
                let min_left = strip.left();
                let max_left = (controls.left() - width).max(min_left);
                let left = (pos.x - bar.drag_grab).clamp(min_left, max_left);
                target_slot(left + width / 2.0, from, tabs, base_left, width, pitch)
            } else {
                bar.drop_at.unwrap_or(from)
            };
            if to != from && action.is_none() {
                action = Some(Action::ReorderTab { from, to });
            }
            bar.drag = None;
            bar.drop_at = None;
        }
    }

    action
}
