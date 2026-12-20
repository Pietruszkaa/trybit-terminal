//! Text fields and sliders.

use std::ops::RangeInclusive;

use egui::{Align, Response, Ui, Vec2};

use crate::theme::Theme;
use crate::ui::material::{shape, space, type_scale};

use super::paint;

/// A single-line text field with the body-medium font and a focus ring.
pub fn text_field(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    height: f32,
    text: &mut String,
    hint: &str,
    enabled: bool,
) -> Response {
    field(
        ui, theme, None, width, height, text, hint, enabled, false, false,
    )
}

/// A single-line field whose value sits in the middle, for short values such as a
/// number or a mount string.
pub fn value_field(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    height: f32,
    text: &mut String,
    hint: &str,
    enabled: bool,
) -> Response {
    field(
        ui, theme, None, width, height, text, hint, enabled, false, true,
    )
}

/// Like [`text_field`], with a fixed id so the field keeps its state across frames.
/// `centred` puts the text and hint in the middle of the box.
#[allow(clippy::too_many_arguments)]
pub fn text_field_id(
    ui: &mut Ui,
    theme: &Theme,
    id: egui::Id,
    width: f32,
    height: f32,
    text: &mut String,
    hint: &str,
    enabled: bool,
    centred: bool,
) -> Response {
    field(
        ui,
        theme,
        Some(id),
        width,
        height,
        text,
        hint,
        enabled,
        false,
        centred,
    )
}

/// A single-line password field: the typed text is masked and centered in the box.
pub fn password_field(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    height: f32,
    text: &mut String,
    hint: &str,
    enabled: bool,
) -> Response {
    field(
        ui, theme, None, width, height, text, hint, enabled, true, true,
    )
}

#[allow(clippy::too_many_arguments)]
fn field(
    ui: &mut Ui,
    theme: &Theme,
    id: Option<egui::Id>,
    width: f32,
    height: f32,
    text: &mut String,
    hint: &str,
    enabled: bool,
    password: bool,
    centred: bool,
) -> Response {
    let style = type_scale::Style::BodyMedium;
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            let mut edit = egui::TextEdit::singleline(text)
                .hint_text(hint)
                .font(style.font());
            if password {
                edit = edit.password(true);
            }
            if centred {
                edit = edit
                    .horizontal_align(Align::Center)
                    .vertical_align(Align::Center);
            }
            if let Some(id) = id {
                edit = edit.id(id);
            }
            ui.add_sized(Vec2::new(width, height), edit)
        })
        .inner;
    if response.has_focus() && enabled {
        paint::focus_ring(
            ui.painter(),
            response.rect,
            shape::radius(shape::SMALL),
            theme,
        );
    }
    response
}

/// A multiline text area with the body-medium font and a focus ring.
pub fn text_area(
    ui: &mut Ui,
    theme: &Theme,
    width: f32,
    height: f32,
    text: &mut String,
    hint: &str,
    enabled: bool,
) -> Response {
    let style = type_scale::Style::BodyMedium;
    let response = ui
        .add_enabled_ui(enabled, |ui| {
            ui.add_sized(
                Vec2::new(width, height),
                egui::TextEdit::multiline(text)
                    .hint_text(hint)
                    .font(style.font()),
            )
        })
        .inner;
    if response.has_focus() && enabled {
        paint::focus_ring(
            ui.painter(),
            response.rect,
            shape::radius(shape::SMALL),
            theme,
        );
    }
    response
}

/// A slider with no value box of its own and a focus ring.
pub struct Slider<'a> {
    value: &'a mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    width: f32,
    height: f32,
    enabled: bool,
}

impl<'a> Slider<'a> {
    /// A 160 pt wide slider on the standard 32 pt height.
    pub fn new(value: &'a mut f64, range: RangeInclusive<f64>) -> Self {
        Self {
            value,
            range,
            step: 1.0,
            width: 160.0,
            height: space::CONTROL,
            enabled: true,
        }
    }

    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// Draws the slider and answers its response.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let response = ui
            .add_enabled_ui(self.enabled, |ui| {
                ui.add_sized(
                    Vec2::new(self.width, self.height),
                    egui::Slider::new(self.value, self.range)
                        .show_value(false)
                        .step_by(self.step),
                )
            })
            .inner;
        if response.has_focus() && self.enabled {
            paint::focus_ring(
                ui.painter(),
                response.rect,
                shape::radius(shape::SMALL),
                theme,
            );
        }
        response
    }
}
