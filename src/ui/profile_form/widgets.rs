//! Reusable widgets of the profile popup: labelled fields, the icon picker, the tile
//! preview and the colour channels.

use egui::{Align, Color32, Layout, Margin, Sense, Stroke, Vec2};

use crate::colour::Colour;
use crate::theme::Theme;
use crate::ui::controls::button::{Button, IconButton, Kind};
use crate::ui::controls::row::paint_tile;
use crate::ui::controls::{field, paint, Look};
use crate::ui::icons::Icon;
use crate::ui::material::roles::Roles;
use crate::ui::material::{shape, type_scale};
use crate::ui::strings;

use super::{Form, FIELD, WIDTH};

/// The side of one icon in the picker, and the gap between two of them.
const ICON_TILE: f32 = 36.0;
const ICON_GAP: f32 = 8.0;
/// How many icons the picker draws in one row.
const ICON_COLUMNS: usize = 8;

/// A field's name, in the size the rest of the popup uses.
pub(super) fn label(theme: &Theme, text: &str) -> egui::RichText {
    let roles = Roles::of(theme);
    egui::RichText::new(text)
        .font(type_scale::Style::BodySmall.font())
        .color(paint::colour(roles.on_surface_variant))
}

/// One labelled text field with a gap under it.
pub(super) fn field(
    ui: &mut egui::Ui,
    theme: &Theme,
    label_text: &str,
    value: &mut String,
    focus: bool,
) {
    field_width(ui, theme, label_text, value, focus, WIDTH);
}

/// One labelled text field of a set width. The label sits close above the field, and the
/// block takes exactly `width` points so two of them can share a row.
pub(super) fn field_width(
    ui: &mut egui::Ui,
    theme: &Theme,
    label_text: &str,
    value: &mut String,
    focus: bool,
    width: f32,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.set_width(width);
        ui.label(label(theme, label_text));
        // Profile fields center their value and hint, as short values read better there.
        let response = field::value_field(ui, theme, width, FIELD, value, label_text, true);
        if focus {
            response.request_focus();
        }
    });
}

/// The curated icon grid in a small card. A press takes that icon and folds the grid away.
pub(super) fn icons(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let roles = Roles::of(theme);
    let mut chosen = None;
    let grid_width = ICON_COLUMNS as f32 * ICON_TILE + (ICON_COLUMNS as f32 - 1.0) * ICON_GAP;
    let inner = WIDTH - 16.0;
    egui::Frame::NONE
        .fill(paint::colour(roles.surface_container))
        .stroke(Stroke::new(1.0_f32, paint::colour(roles.outline)))
        .corner_radius(shape::radius(shape::SMALL))
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(inner);
            ui.horizontal(|ui| {
                ui.add_space(((inner - grid_width) / 2.0).max(0.0));
                egui::Grid::new("profile-icons")
                    .num_columns(ICON_COLUMNS)
                    .spacing([ICON_GAP, ICON_GAP])
                    .show(ui, |ui| {
                        for (index, icon) in Icon::CURATED.iter().enumerate() {
                            let selected = form.icon == icon.name();
                            if IconButton::new(*icon)
                                .size(ICON_TILE)
                                .selected(selected)
                                .show(ui, theme)
                                .clicked()
                            {
                                chosen = Some(icon.name().to_string());
                            }
                            if (index + 1) % ICON_COLUMNS == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        });
    if let Some(name) = chosen {
        form.icon = name;
        form.choose_icon = false;
    }
}

/// The chosen icon on the chosen colour, above the body: it stays in view while everything
/// under it scrolls, and it is the tile the profile will draw.
pub(super) fn preview(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let icon = Icon::named(&form.icon).unwrap_or(Icon::FALLBACK);
    // A tile with no colour of its own takes the sidebar's default, `ui.surface_2`.
    let background = form.colour.unwrap_or(theme.ui.surface_2);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        paint_tile(
            ui.painter(),
            theme,
            rect,
            Some(background),
            icon,
            Look::ENABLED,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.label(label(theme, strings::PROFILE_FORM_ICON));
            ui.label(
                egui::RichText::new(if form.icon.is_empty() {
                    icon.name().to_string()
                } else {
                    form.icon.clone()
                })
                .font(type_scale::Style::BodyMedium.font()),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let word = if form.choose_icon {
                strings::PROFILE_HIDE_ICONS
            } else {
                strings::PROFILE_CHOOSE_ICON
            };
            if Button::new(word)
                .kind(Kind::Tonal)
                .show(ui, theme)
                .clicked()
            {
                form.choose_icon = !form.choose_icon;
            }
        });
    });
}

/// The tile colour: a hue and saturation wheel with a marker, and a brightness slider
/// beside it. A press or drag inside the wheel sets hue by the angle and saturation by
/// the distance from the middle.
pub(super) fn colour_picker(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let roles = Roles::of(theme);
    let start = form.colour.unwrap_or(roles.primary);
    let (hue, saturation, value) = start.to_hsv();
    let mut level = f64::from(value);
    let radius = 52.0;
    ui.horizontal(|ui| {
        let (wheel, response) =
            ui.allocate_exact_size(Vec2::splat(radius * 2.0 + 8.0), Sense::click_and_drag());
        let centre = wheel.center();
        let painter = ui.painter();
        // The wheel: concentric rings, each split into small wedges, coloured from white in
        // the middle to the pure hue at the rim. A little under 400 flat shapes, drawn only
        // while the popup is open.
        const RINGS: usize = 9;
        const SEGMENTS: usize = 40;
        for ring in 0..RINGS {
            let inner = radius * ring as f32 / RINGS as f32;
            let outer = radius * (ring + 1) as f32 / RINGS as f32;
            let sat = (ring as f32 + 0.5) / RINGS as f32;
            for segment in 0..SEGMENTS {
                let a0 = std::f32::consts::TAU * segment as f32 / SEGMENTS as f32;
                let a1 = std::f32::consts::TAU * (segment + 1) as f32 / SEGMENTS as f32;
                let hue_at = (segment as f32 + 0.5) / SEGMENTS as f32 * 360.0;
                let points = vec![
                    centre + Vec2::new(a0.cos(), a0.sin()) * inner,
                    centre + Vec2::new(a0.cos(), a0.sin()) * outer,
                    centre + Vec2::new(a1.cos(), a1.sin()) * outer,
                    centre + Vec2::new(a1.cos(), a1.sin()) * inner,
                ];
                painter.add(egui::Shape::convex_polygon(
                    points,
                    colour(Colour::from_hsv(hue_at, sat, value)),
                    Stroke::NONE,
                ));
            }
        }
        painter.circle_stroke(
            centre,
            radius,
            Stroke::new(1.0_f32, paint::colour(roles.outline)),
        );
        let angle = hue.to_radians();
        let marker = centre + Vec2::new(angle.cos(), angle.sin()) * (radius * saturation);
        painter.circle_filled(marker, 5.0, paint::colour(roles.on_surface));
        painter.circle_stroke(
            marker,
            5.0,
            Stroke::new(2.0_f32, paint::colour(roles.surface)),
        );
        if let Some(at) = response.interact_pointer_pos() {
            if response.clicked() || response.dragged() {
                let offset = at - centre;
                let distance = offset.length();
                let sat = (distance / radius).clamp(0.0, 1.0);
                let hue = if distance < 0.5 {
                    hue
                } else {
                    offset.y.atan2(offset.x).to_degrees().rem_euclid(360.0)
                };
                form.colour = Some(Colour::from_hsv(hue, sat, value));
            }
        }
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_space(10.0);
            ui.label(label(theme, strings::PROFILE_VALUE));
            let response = field::Slider::new(&mut level, 0.0..=1.0)
                .size(240.0, FIELD)
                .show(ui, theme);
            if response.changed() {
                let current = form.colour.unwrap_or(roles.primary).to_hsv();
                form.colour = Some(Colour::from_hsv(current.0, current.1, level as f32));
            }
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(form.colour.unwrap_or(roles.primary).to_hex())
                    .font(type_scale::Style::BodySmall.font())
                    .color(paint::colour(roles.on_surface_variant)),
            );
        });
    });
}

fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
