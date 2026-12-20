//! Controls that pick a value: the switch, the segmented choice and the select menu.

use egui::{Align2, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::colour::Colour;
use crate::theme::Theme;
use crate::ui::material::roles::{self, Roles, State};
use crate::ui::material::{motion, shape, space, type_scale};

use super::paint;
use super::state::Look;

/// The width of a switch.
pub const SWITCH_WIDTH: f32 = 40.0;
/// The height of a switch.
pub const SWITCH_HEIGHT: f32 = 24.0;
/// How far the thumb sits from the track's edge.
const THUMB_INSET: f32 = 4.0;

/// An on/off switch. A click flips it and the thumb slides over the short motion time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Switch {
    on: bool,
    enabled: bool,
}

impl Switch {
    pub fn new(on: bool) -> Self {
        Self { on, enabled: true }
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// The track fill, the thumb fill and the optional outline, for this state.
    pub fn colours(&self, theme: &Theme) -> (Colour, Colour, Option<Colour>) {
        let roles = Roles::of(theme);
        let (track, thumb, outline) = if self.on {
            (roles.primary, roles.on_primary, None)
        } else {
            (
                roles.surface_container_highest,
                roles.on_surface_variant,
                Some(roles.outline),
            )
        };
        if self.enabled {
            (track, thumb, outline)
        } else {
            let track = roles::disabled_container(roles.surface, roles.on_surface);
            let content = if self.on {
                roles.on_primary
            } else {
                roles.on_surface_variant
            };
            let thumb = roles::disabled_content(track, content);
            let outline = outline.map(|edge| roles::disabled_content(roles.surface, edge));
            (track, thumb, outline)
        }
    }

    /// Draws the switch and answers its response.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(SWITCH_WIDTH, SWITCH_HEIGHT),
            paint::sense(self.enabled),
        );
        let response = paint::hand(response, self.enabled);
        let look = Look::of(&response, self.enabled);
        let roles = Roles::of(theme);
        let (track, thumb, outline) = self.colours(theme);
        let painter = ui.painter();
        let radius = shape::pill(rect.height());
        painter.rect_filled(rect, radius, paint::colour(track));
        if let Some(edge) = outline {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, paint::colour(edge)),
                StrokeKind::Inside,
            );
        }
        let content = if self.on {
            roles.on_primary
        } else {
            roles.on_surface
        };
        paint::layer(painter, rect, radius, content, look.state);
        let slide = ui
            .ctx()
            .animate_bool_with_time(response.id, self.on, motion::SHORT);
        let thumb_radius = rect.height() / 2.0 - THUMB_INSET;
        let travel = rect.width() - 2.0 * (THUMB_INSET + thumb_radius);
        let x = rect.left() + THUMB_INSET + thumb_radius + slide * travel;
        painter.circle_filled(
            egui::pos2(x, rect.center().y),
            thumb_radius,
            paint::colour(thumb),
        );
        if response.has_focus() && self.enabled {
            paint::focus_ring(painter, rect, radius, theme);
        }
        response
    }
}

/// A row of options where one is chosen. A click on another option answers its index.
#[derive(Debug, Clone, Copy)]
pub struct Segmented<'a> {
    options: &'a [&'a str],
    selected: usize,
    enabled: bool,
}

impl<'a> Segmented<'a> {
    pub fn new(options: &'a [&'a str], selected: usize) -> Self {
        Self {
            options,
            selected,
            enabled: true,
        }
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// Draws the row and answers its response and the clicked option, if any.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> (Response, Option<usize>) {
        let style = type_scale::Style::LabelLarge;
        let fill = paint::colour(theme.ui.text);
        let widths: Vec<f32> = self
            .options
            .iter()
            .map(|option| {
                let galley = ui
                    .painter()
                    .layout_no_wrap((*option).to_owned(), style.font(), fill);
                galley.size().x + 2.0 * space::MD
            })
            .collect();
        let total: f32 = widths.iter().sum();
        let (rect, outer) =
            ui.allocate_exact_size(Vec2::new(total, space::CONTROL), Sense::hover());
        let roles = Roles::of(theme);
        let painter = ui.painter().clone();
        let radius = shape::radius(shape::SMALL);
        painter.rect_filled(rect, radius, paint::colour(roles.surface_container));
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, paint::colour(roles.outline)),
            StrokeKind::Inside,
        );
        let mut chosen = None;
        let mut x = rect.left();
        for (index, (option, width)) in self.options.iter().zip(widths.iter()).enumerate() {
            let segment = egui::Rect::from_min_size(
                egui::pos2(x, rect.top()),
                Vec2::new(*width, rect.height()),
            );
            x += width;
            let response = ui.interact(segment, outer.id.with(index), paint::sense(self.enabled));
            let response = paint::hand(response, self.enabled);
            let look = Look::of(&response, self.enabled);
            let inner = segment.shrink(3.0);
            let inner_radius = shape::radius(shape::SMALL);
            let ink = if index == self.selected {
                let (fill, ink) = if look.disabled {
                    let fill = roles::disabled_container(roles.surface, roles.on_surface);
                    (fill, roles::disabled_content(fill, roles.primary))
                } else {
                    (
                        roles::state_layer(
                            roles.primary_container,
                            roles.on_primary_container,
                            look.state,
                        ),
                        roles.primary,
                    )
                };
                painter.rect_filled(inner, inner_radius, paint::colour(fill));
                ink
            } else {
                let content = if look.state == State::Enabled {
                    roles.on_surface_variant
                } else {
                    roles.on_surface
                };
                paint::layer(&painter, inner, inner_radius, content, look.state);
                look.ink(theme, content)
            };
            painter.text(
                segment.center(),
                Align2::CENTER_CENTER,
                *option,
                style.font(),
                paint::colour(ink),
            );
            if response.has_focus() && self.enabled {
                paint::focus_ring(&painter, inner, inner_radius, theme);
            }
            if response.clicked() && self.enabled {
                chosen = Some(index);
            }
        }
        (outer, chosen)
    }
}

/// A select menu. Answers the picked index, or `None` while nothing was picked.
pub fn select(
    ui: &mut Ui,
    theme: &Theme,
    id: &str,
    width: f32,
    options: &[&str],
    selected: usize,
    enabled: bool,
) -> Option<usize> {
    let roles = Roles::of(theme);
    let style = type_scale::Style::BodyMedium;
    let mut chosen = None;
    // Room around the selected word and around each item of the list, so the text
    // never touches the box.
    let padding = Vec2::new(space::MD, space::SM);
    ui.add_enabled_ui(enabled, |ui| {
        ui.spacing_mut().button_padding = padding;
        egui::ComboBox::from_id_salt(id)
            .width(width)
            .popup_style(egui::style::StyleModifier::new(move |style| {
                egui::containers::menu::menu_style(style);
                style.spacing.button_padding = padding;
            }))
            .selected_text(
                egui::RichText::new(options.get(selected).copied().unwrap_or(""))
                    .font(style.font())
                    .color(paint::colour(roles.on_surface)),
            )
            .show_ui(ui, |ui| {
                for (index, option) in options.iter().enumerate() {
                    let text = egui::RichText::new(*option).font(style.font());
                    if ui.selectable_label(index == selected, text).clicked() {
                        chosen = Some(index);
                    }
                }
            });
    });
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_is_primary_when_on_and_outlined_when_off() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        assert_eq!(
            Switch::new(true).colours(&theme),
            (roles.primary, roles.on_primary, None)
        );
        assert_eq!(
            Switch::new(false).colours(&theme),
            (
                roles.surface_container_highest,
                roles.on_surface_variant,
                Some(roles.outline)
            )
        );
    }

    #[test]
    fn a_disabled_switch_loses_its_state_and_dims() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let (track, thumb, outline) = Switch::new(false).enabled(false).colours(&theme);
        assert_eq!(
            track,
            roles::disabled_container(roles.surface, roles.on_surface)
        );
        assert_eq!(
            thumb,
            roles::disabled_content(track, roles.on_surface_variant)
        );
        assert_eq!(
            outline,
            Some(roles::disabled_content(roles.surface, roles.outline))
        );
        let (track, _, _) = Switch::new(true).enabled(false).colours(&theme);
        assert_eq!(
            track,
            roles::disabled_container(roles.surface, roles.on_surface)
        );
    }
}
