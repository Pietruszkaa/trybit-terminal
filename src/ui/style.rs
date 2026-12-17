//! The shared look of the shell's widgets: buttons, lists, fields and sliders.
//!
//! One theme is pushed into egui's visuals each frame, so every standard widget in the
//! settings panel, the popups and the palettes draws with the same tokens: rounded
//! corners, `ui.surface` and `ui.surface_2` fills, `ui.border` strokes, `ui.accent` for
//! selection and `ui.text` for words. List rows use the same fills through [`row`].

use egui::{Color32, CornerRadius, Stroke};

use crate::colour::Colour;
use crate::theme::Theme;

/// How rounded a control or a list row is, in logical points.
pub const RADIUS: u8 = 8;
/// How rounded a row inside a list is.
pub const ROW_RADIUS: u8 = 6;

fn colour(colour: Colour) -> Color32 {
    Color32::from_rgb(colour.r, colour.g, colour.b)
}

/// Pushes the theme's tokens into egui's visuals for this frame.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let ui = &theme.ui;
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(colour(ui.text));
    visuals.panel_fill = colour(ui.bg);
    visuals.window_fill = colour(ui.surface);
    visuals.window_stroke = Stroke::new(1.0_f32, colour(ui.border));
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.extreme_bg_color = colour(ui.bg);
    visuals.text_edit_bg_color = Some(colour(ui.bg));
    visuals.faint_bg_color = colour(ui.surface);
    visuals.code_bg_color = colour(ui.surface_2);
    visuals.hyperlink_color = colour(ui.accent);
    visuals.selection = egui::style::Selection {
        bg_fill: colour(ui.accent),
        stroke: Stroke::new(1.0_f32, colour(ui.accent_contrast)),
    };
    visuals.slider_trailing_fill = true;
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = colour(ui.surface);
    widgets.noninteractive.weak_bg_fill = colour(ui.surface);
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, colour(ui.border));
    widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, colour(ui.text_muted));
    widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS);
    widgets.inactive.bg_fill = colour(ui.surface_2);
    widgets.inactive.weak_bg_fill = colour(ui.surface_2);
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, colour(ui.border));
    widgets.inactive.fg_stroke = Stroke::new(1.0_f32, colour(ui.text));
    widgets.inactive.corner_radius = CornerRadius::same(RADIUS);
    widgets.hovered.bg_fill = colour(ui.surface);
    widgets.hovered.weak_bg_fill = colour(ui.surface);
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, colour(ui.accent));
    widgets.hovered.fg_stroke = Stroke::new(1.0_f32, colour(ui.text));
    widgets.hovered.corner_radius = CornerRadius::same(RADIUS);
    widgets.active.bg_fill = colour(ui.surface_2);
    widgets.active.weak_bg_fill = colour(ui.surface_2);
    widgets.active.bg_stroke = Stroke::new(1.0_f32, colour(ui.accent));
    widgets.active.fg_stroke = Stroke::new(1.0_f32, colour(ui.text));
    widgets.active.corner_radius = CornerRadius::same(RADIUS);
    widgets.open.bg_fill = colour(ui.surface);
    widgets.open.weak_bg_fill = colour(ui.surface);
    widgets.open.bg_stroke = Stroke::new(1.0_f32, colour(ui.border));
    widgets.open.fg_stroke = Stroke::new(1.0_f32, colour(ui.text));
    widgets.open.corner_radius = CornerRadius::same(RADIUS);
    ctx.set_visuals(visuals);
}

/// Paints one list row, highlighted when selected and softly filled on hover.
pub fn row(
    painter: &egui::Painter,
    theme: &Theme,
    rect: egui::Rect,
    selected: bool,
    hovered: bool,
) {
    if selected {
        painter.rect_filled(
            rect,
            CornerRadius::same(ROW_RADIUS),
            colour(theme.ui.accent),
        );
    } else if hovered {
        painter.rect_filled(
            rect,
            CornerRadius::same(ROW_RADIUS),
            colour(theme.ui.surface_2),
        );
        painter.rect_stroke(
            rect,
            CornerRadius::same(ROW_RADIUS),
            Stroke::new(1.0_f32, colour(theme.ui.border)),
            egui::StrokeKind::Inside,
        );
    }
}

/// The ink of one list row: the accent's contrasting colour when selected, `ui.text`
/// otherwise.
pub fn row_ink(theme: &Theme, selected: bool) -> Colour {
    if selected {
        theme.ui.accent_contrast
    } else {
        theme.ui.text
    }
}
