//! The bar's chrome: the logo and the three window buttons at its right end.

use egui::{CornerRadius, CursorIcon, Rect, Stroke, Vec2};

use crate::theme::Ui;
use crate::ui::icons::Icon;

use super::{colour, Action, Bar, CONTROL};

/// Left and right edge of the bar.
const PADDING: f32 = 10.0;
/// The box the window button's icon is drawn in.
const CONTROL_ICON: f32 = 16.0;
/// The radius of one dot of the logo, in points. The chevron is two and a half dots tall
/// on each side, so the whole logo stands 27 points high in a 38 point bar.
const DOT: f32 = 2.6;
/// The logo's own proportions come from `logo/trybit-dark.svg`: a 120x80 box, a
/// chevron from 17 to 46 across and 15 to 65 down with a stroke of 12, and three dots of
/// radius 6 at 63, 80 and 97 across. This is the one scale that fits them together, with
/// the dots at `DOT`.
const LOGO: f32 = DOT / 6.0;
const CHEVRON_STROKE: f32 = 12.0 * LOGO;
const AFTER_LOGO: f32 = 12.0;

/// Draws the logo when it is on, and answers where the tab strip starts.
pub(super) fn logo(ui: &egui::Ui, ui_theme: &Ui, full: Rect, bar: &mut Bar, logo: bool) -> f32 {
    let middle = full.center().y;
    let mut x = full.left() + PADDING;
    // The logo: a chevron in `chev`, then three dots in `led1` to `led3`, at the
    // proportions of the brand's own drawing. With the logo hidden the tabs take its
    // place.
    if logo {
        let chevron = x + CHEVRON_STROKE / 2.0;
        let half = 25.0 * LOGO;
        let wide = 29.0 * LOGO;
        // Two thick segments and a circle at each end and at the point: the drawing has
        // round caps and a round join, and this layer's stroke has neither.
        let ink = colour(ui_theme.chev);
        let tip = egui::pos2(chevron, middle - half);
        let elbow = egui::pos2(chevron + wide, middle);
        let foot = egui::pos2(chevron, middle + half);
        for (from, to) in [(tip, elbow), (elbow, foot)] {
            ui.painter()
                .line_segment([from, to], Stroke::new(CHEVRON_STROKE, ink));
        }
        for at in [tip, elbow, foot] {
            ui.painter().circle_filled(at, CHEVRON_STROKE / 2.0, ink);
        }
        for (index, led) in [ui_theme.led1, ui_theme.led2, ui_theme.led3]
            .into_iter()
            .enumerate()
        {
            let at = chevron + (63.0 - 17.0 + 17.0 * index as f32) * LOGO;
            ui.painter()
                .circle_filled(egui::pos2(at, middle), DOT, colour(led));
        }
        let logo = Rect::from_min_max(
            egui::pos2(x, middle - half - CHEVRON_STROKE / 2.0),
            egui::pos2(
                chevron + (103.0 - 17.0) * LOGO + CHEVRON_STROKE / 2.0,
                middle + half + CHEVRON_STROKE / 2.0,
            ),
        );
        bar.logo = logo;
        x = logo.right() + AFTER_LOGO;
    } else {
        bar.logo = Rect::NOTHING;
    }
    x
}

/// The room the three window buttons take at the right end of the bar.
pub(super) fn controls(full: Rect) -> Rect {
    Rect::from_min_max(
        egui::pos2(full.right() - 3.0 * CONTROL, full.top()),
        egui::pos2(full.right(), full.bottom()),
    )
}

/// The settings button, just left of the window buttons, while the sidebar is hidden.
/// It keeps Settings reachable when the rail is off.
pub(super) fn settings_button(
    ui: &egui::Ui,
    ui_theme: &Ui,
    controls: Rect,
    bar: &mut Bar,
) -> Option<Action> {
    let rect = Rect::from_min_max(
        egui::pos2(controls.left() - super::CONTROL - 4.0, controls.top()),
        egui::pos2(controls.left() - 4.0, controls.bottom()),
    );
    let response = ui
        .interact(rect, ui.id().with("title-settings"), egui::Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let hovered = response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), colour(ui_theme.surface_2));
    }
    let tint = if hovered {
        colour(ui_theme.text)
    } else {
        colour(ui_theme.text_muted)
    };
    let boxed = Rect::from_center_size(rect.center(), Vec2::splat(CONTROL_ICON));
    for shape in Icon::Settings.shapes(boxed, tint) {
        ui.painter().add(shape);
    }
    bar.settings = rect;
    bar.hits.push((rect, Action::Settings));
    response.clicked().then_some(Action::Settings)
}

/// The window buttons: a line, a square and a cross, at the bar's right end. The close
/// one turns red under the pointer, as a tab's cross does.
pub(super) fn window_buttons(
    ui: &egui::Ui,
    ui_theme: &Ui,
    controls: Rect,
    bar: &mut Bar,
) -> Option<Action> {
    let mut action = None;
    let buttons = [
        (Icon::Minimize, Action::Minimize, false),
        (Icon::Maximize, Action::Maximize, false),
        (Icon::Close, Action::CloseWindow, true),
    ];
    for (index, (icon, wanted, danger)) in buttons.into_iter().enumerate() {
        let rect = Rect::from_min_max(
            egui::pos2(controls.left() + index as f32 * CONTROL, controls.top()),
            egui::pos2(
                controls.left() + (index as f32 + 1.0) * CONTROL,
                controls.bottom(),
            ),
        );
        let response = ui
            .interact(rect, ui.id().with(("window", index)), egui::Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let hovered = response.hovered();
        if hovered {
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                colour(if danger {
                    ui_theme.danger
                } else {
                    ui_theme.surface_2
                }),
            );
        }
        let tint = if hovered && danger {
            colour(ui_theme.accent_contrast)
        } else {
            colour(ui_theme.text_muted)
        };
        let boxed = Rect::from_center_size(rect.center(), Vec2::splat(CONTROL_ICON));
        for shape in icon.shapes(boxed, tint) {
            ui.painter().add(shape);
        }
        bar.hits.push((rect, wanted.clone()));
        if response.clicked() {
            action = Some(wanted);
        }
    }
    action
}
