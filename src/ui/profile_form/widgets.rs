//! Reusable widgets of the profile popup: labelled fields, the icon picker, the tile
//! preview and the colour channels.

use egui::{Align, Color32, CornerRadius, Layout, Sense, Stroke, Vec2};

use crate::colour::Colour;
use crate::theme::Theme;
use crate::ui::icons::Icon;
use crate::ui::strings;

use super::{Form, FIELD, WIDTH};

/// The side of one icon in the picker.
const ICON_TILE: f32 = 36.0;
/// How many icons the picker draws in one row.
const ICON_COLUMNS: usize = 8;

/// A field's name, in the size the rest of the popup uses.
pub(super) fn label(theme: &Theme, text: &str) -> egui::RichText {
    egui::RichText::new(text)
        .size(13.0)
        .color(colour(theme.ui.text_muted))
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

/// One labelled text field of a set width, with a gap under it.
pub(super) fn field_width(
    ui: &mut egui::Ui,
    theme: &Theme,
    label_text: &str,
    value: &mut String,
    focus: bool,
    width: f32,
) {
    ui.label(label(theme, label_text));
    let response = ui.add_sized(
        Vec2::new(width, FIELD),
        egui::TextEdit::singleline(value).hint_text(label_text),
    );
    if focus {
        response.request_focus();
    }
    ui.add_space(4.0);
}

/// The curated icon grid. A press takes that icon and folds the grid away.
pub(super) fn icons(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let mut chosen = None;
    egui::Grid::new("profile-icons")
        .num_columns(ICON_COLUMNS)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for (index, icon) in Icon::CURATED.iter().enumerate() {
                let selected = form.icon == icon.name();
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::splat(ICON_TILE), Sense::click());
                let fill = if response.hovered() || selected {
                    theme.ui.surface
                } else {
                    theme.ui.bg
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(8), colour(fill));
                let tint = if selected {
                    theme.ui.accent
                } else {
                    theme.ui.text
                };
                ui.painter()
                    .extend(icon.shapes(rect.shrink(8.0), colour(tint)));
                if response.clicked() {
                    chosen = Some(icon.name().to_string());
                }
                if (index + 1) % ICON_COLUMNS == 0 {
                    ui.end_row();
                }
            }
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
    let ink = match form.colour {
        Some(chosen) => colour(crate::theme::ink(chosen)),
        None => colour(theme.ui.text),
    };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(10), colour(background));
        // The edge keeps a tile the colour of the popup from vanishing into it.
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(10),
            Stroke::new(1.0_f32, colour(theme.ui.border)),
            egui::StrokeKind::Inside,
        );
        ui.painter().extend(icon.shapes(rect.shrink(9.0), ink));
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
                .size(14.0),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let word = if form.choose_icon {
                strings::PROFILE_HIDE_ICONS
            } else {
                strings::PROFILE_CHOOSE_ICON
            };
            if ui
                .add_sized(Vec2::new(160.0, 30.0), egui::Button::new(word))
                .clicked()
            {
                form.choose_icon = !form.choose_icon;
            }
        });
    });
}

/// The tile colour as a circular picker: a hue and saturation wheel with a marker, and a
/// brightness slider under it. A press or drag inside the wheel sets hue by the angle and
/// saturation by the distance from the middle.
pub(super) fn colour_picker(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let start = form.colour.unwrap_or(theme.ui.accent);
    let (hue, saturation, mut value) = start.to_hsv();
    let radius = 62.0;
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
        Stroke::new(1.0_f32, colour(theme.ui.border)),
    );
    let angle = hue.to_radians();
    let marker = centre + Vec2::new(angle.cos(), angle.sin()) * (radius * saturation);
    painter.circle_filled(marker, 5.0, colour(theme.ui.text));
    painter.circle_stroke(marker, 5.0, Stroke::new(2.0_f32, colour(theme.ui.bg)));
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
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(76.0, FIELD),
            egui::Label::new(label(theme, strings::PROFILE_VALUE)),
        );
        let response = ui.add_sized(
            Vec2::new(WIDTH - 90.0, FIELD),
            egui::Slider::new(&mut value, 0.0..=1.0).show_value(false),
        );
        if response.changed() {
            let current = form.colour.unwrap_or(theme.ui.accent).to_hsv();
            form.colour = Some(Colour::from_hsv(current.0, current.1, value));
        }
    });
}

pub(super) fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
