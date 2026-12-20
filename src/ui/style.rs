//! Pushes the Material rules into egui's visuals: buttons, lists, fields and sliders.
//!
//! One theme is pushed into egui's visuals each frame, so every standard widget in the
//! settings panel, the popups and the palettes draws with the same roles: shapes from
//! `material::shape`, state layers from `material::roles`, text styles from
//! `material::type_scale`.

use egui::{Stroke, TextStyle};

use crate::theme::Theme;

use super::controls::paint;
use super::material::roles::{self, Roles, State};
use super::material::{shape, type_scale};

/// Pushes the theme's Material roles into egui's visuals for this frame.
pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let roles = Roles::of(theme);
    let fill = |state: State| {
        paint::colour(roles::state_layer(
            roles.surface_container,
            roles.on_surface,
            state,
        ))
    };
    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(paint::colour(roles.on_surface));
    visuals.panel_fill = paint::colour(roles.background);
    visuals.window_fill = paint::colour(roles.surface_container_high);
    visuals.window_stroke = Stroke::new(1.0_f32, paint::colour(roles.outline));
    visuals.window_corner_radius = shape::radius(shape::LARGE);
    visuals.menu_corner_radius = shape::radius(shape::MEDIUM);
    visuals.extreme_bg_color = paint::colour(roles.background);
    visuals.text_edit_bg_color = Some(paint::colour(roles.surface_container));
    visuals.faint_bg_color = paint::colour(roles.surface);
    visuals.code_bg_color = paint::colour(roles.surface_container);
    visuals.hyperlink_color = paint::colour(roles.primary);
    visuals.selection = egui::style::Selection {
        bg_fill: paint::colour(roles.primary),
        stroke: Stroke::new(1.0_f32, paint::colour(roles.on_primary)),
    };
    visuals.slider_trailing_fill = true;
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = paint::colour(roles.surface);
    widgets.noninteractive.weak_bg_fill = paint::colour(roles.surface);
    widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, paint::colour(roles.outline));
    widgets.noninteractive.fg_stroke =
        Stroke::new(1.0_f32, paint::colour(roles.on_surface_variant));
    widgets.noninteractive.corner_radius = shape::radius(shape::SMALL);
    widgets.inactive.bg_fill = paint::colour(roles.surface_container);
    widgets.inactive.weak_bg_fill = paint::colour(roles.surface_container);
    widgets.inactive.bg_stroke = Stroke::new(1.0_f32, paint::colour(roles.outline));
    widgets.inactive.fg_stroke = Stroke::new(1.0_f32, paint::colour(roles.on_surface));
    widgets.inactive.corner_radius = shape::radius(shape::SMALL);
    widgets.hovered.bg_fill = fill(State::Hovered);
    widgets.hovered.weak_bg_fill = fill(State::Hovered);
    widgets.hovered.bg_stroke = Stroke::new(1.0_f32, paint::colour(roles.outline));
    widgets.hovered.fg_stroke = Stroke::new(1.0_f32, paint::colour(roles.on_surface));
    widgets.hovered.corner_radius = shape::radius(shape::SMALL);
    widgets.active.bg_fill = fill(State::Pressed);
    widgets.active.weak_bg_fill = fill(State::Pressed);
    widgets.active.bg_stroke = Stroke::new(1.0_f32, paint::colour(roles.outline));
    widgets.active.fg_stroke = Stroke::new(1.0_f32, paint::colour(roles.on_surface));
    widgets.active.corner_radius = shape::radius(shape::SMALL);
    widgets.open.bg_fill = paint::colour(roles.surface_container_high);
    widgets.open.weak_bg_fill = paint::colour(roles.surface_container_high);
    widgets.open.bg_stroke = Stroke::new(1.0_f32, paint::colour(roles.outline));
    widgets.open.fg_stroke = Stroke::new(1.0_f32, paint::colour(roles.on_surface));
    widgets.open.corner_radius = shape::radius(shape::SMALL);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style
            .text_styles
            .insert(TextStyle::Body, type_scale::Style::BodyMedium.font());
        style
            .text_styles
            .insert(TextStyle::Button, type_scale::Style::LabelLarge.font());
        style
            .text_styles
            .insert(TextStyle::Small, type_scale::Style::BodySmall.font());
        style
            .text_styles
            .insert(TextStyle::Heading, type_scale::Style::TitleMedium.font());
    });
}
