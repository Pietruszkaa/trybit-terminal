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

/// The tile colour: three sliders, one per channel, 0 to 255, and the colour they make.
pub(super) fn channels(ui: &mut egui::Ui, theme: &Theme, form: &mut Form) {
    let start = form.colour.unwrap_or(theme.ui.accent);
    let (mut r, mut g, mut b) = (start.r, start.g, start.b);
    let mut touched = false;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(FIELD), Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), colour(start));
    });
    for (word, value) in [
        (strings::PROFILE_CHANNEL_RED, &mut r),
        (strings::PROFILE_CHANNEL_GREEN, &mut g),
        (strings::PROFILE_CHANNEL_BLUE, &mut b),
    ] {
        ui.horizontal(|ui| {
            ui.add_sized(Vec2::new(18.0, FIELD), egui::Label::new(label(theme, word)));
            touched |= ui
                .add_sized(
                    Vec2::new(WIDTH - 40.0, FIELD),
                    egui::Slider::new(value, 0..=255).show_value(true),
                )
                .changed();
        });
    }
    if touched {
        form.colour = Some(Colour { r, g, b });
    }
}

pub(super) fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}
