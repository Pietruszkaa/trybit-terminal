//! Rows, tiles, navigation items and chips: the flat parts of the shell.

use egui::{Align2, Painter, Rect, Response, Sense, Ui, Vec2};

use crate::colour::Colour;
use crate::theme::Theme;
use crate::ui::icons::Icon;
use crate::ui::material::roles::{self, Roles, State};
use crate::ui::material::{shape, space, type_scale};

use super::paint;
use super::state::Look;

/// The fill of one list row: the accent when selected, a hover layer otherwise.
pub fn colours(theme: &Theme, selected: bool, hovered: bool) -> Option<Colour> {
    let roles = Roles::of(theme);
    if selected {
        Some(roles.primary)
    } else if hovered {
        Some(roles::state_layer(
            roles.surface,
            roles.on_surface,
            State::Hovered,
        ))
    } else {
        None
    }
}

/// Paints one list row, highlighted when selected and layered on hover.
pub fn paint_row(painter: &Painter, theme: &Theme, rect: Rect, selected: bool, hovered: bool) {
    if let Some(fill) = colours(theme, selected, hovered) {
        painter.rect_filled(rect, shape::radius(shape::SMALL), paint::colour(fill));
    }
}

/// The ink of one list row: the accent's contrasting colour when selected.
pub fn ink(theme: &Theme, selected: bool) -> Colour {
    let roles = Roles::of(theme);
    if selected {
        roles.on_primary
    } else {
        roles.on_surface
    }
}

/// One row of a navigation list, such as the Settings groups: an icon, a label and a pill
/// when selected.
#[derive(Debug, Clone, Copy)]
pub struct NavItem<'a> {
    icon: Icon,
    label: &'a str,
    selected: bool,
    enabled: bool,
}

impl<'a> NavItem<'a> {
    pub fn new(icon: Icon, label: &'a str) -> Self {
        Self {
            icon,
            label,
            selected: false,
            enabled: true,
        }
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// The fill and the icon and text ink of one look. A `None` fill is transparent.
    pub fn colours(&self, theme: &Theme, look: Look) -> (Option<Colour>, Colour) {
        let roles = Roles::of(theme);
        if look.disabled {
            return (
                None,
                roles::disabled_content(roles.surface, roles.on_surface_variant),
            );
        }
        if self.selected {
            let fill = roles::state_layer(
                roles.primary_container,
                roles.on_primary_container,
                look.state,
            );
            (Some(fill), roles.primary)
        } else {
            let content = if look.state == State::Enabled {
                roles.on_surface_variant
            } else {
                roles.on_surface
            };
            (None, content)
        }
    }

    /// Draws the item at the available width and answers its response.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let (rect, response) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), space::ROW),
            paint::sense(self.enabled),
        );
        let response = paint::hand(response, self.enabled);
        let look = Look::of(&response, self.enabled);
        let (fill, content) = self.colours(theme, look);
        let painter = ui.painter();
        let radius = shape::pill(rect.height());
        paint::surface(painter, rect, radius, fill, content, look);
        let ink = paint::colour(content);
        let icon_box = Rect::from_center_size(
            egui::pos2(rect.left() + space::MD + 9.0, rect.center().y),
            Vec2::splat(18.0),
        );
        painter.extend(self.icon.shapes(icon_box, ink));
        painter.text(
            egui::pos2(icon_box.right() + space::MD, rect.center().y),
            Align2::LEFT_CENTER,
            self.label,
            type_scale::Style::LabelLarge.font(),
            ink,
        );
        if response.has_focus() && self.enabled {
            paint::focus_ring(painter, rect, radius, theme);
        }
        response
    }
}

/// The fill and the ink of one tile. `None` is a neutral tile: the surface container with
/// the muted ink; `Some` is a profile colour with the ink that reads on it.
pub fn tile_colours(theme: &Theme, background: Option<Colour>, look: Look) -> (Colour, Colour) {
    let roles = Roles::of(theme);
    let (base, content) = match background {
        Some(background) => (background, crate::theme::ink(background)),
        None => {
            let content = if look.state == State::Enabled {
                roles.on_surface_variant
            } else {
                roles.on_surface
            };
            (roles.surface_container, content)
        }
    };
    if look.disabled {
        let fill = roles::disabled_container(roles.surface, roles.on_surface);
        return (fill, roles::disabled_content(fill, content));
    }
    (roles::state_layer(base, content, look.state), content)
}

/// Paints a rail tile: a rounded square with its icon in the tile's ink.
pub fn paint_tile(
    painter: &Painter,
    theme: &Theme,
    rect: Rect,
    background: Option<Colour>,
    icon: Icon,
    look: Look,
) {
    let (fill, content) = tile_colours(theme, background, look);
    painter.rect_filled(rect, shape::radius(shape::MEDIUM), paint::colour(fill));
    painter.extend(icon.shapes(rect.shrink(rect.width() * 0.24), paint::colour(content)));
}

/// A small pill of text, such as a key chord or a tag.
pub fn chip(ui: &mut Ui, theme: &Theme, text: &str) -> Response {
    let style = type_scale::Style::LabelMedium;
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), style.font(), paint::colour(theme.ui.text));
    let size = Vec2::new(galley.size().x + 2.0 * space::SM, 22.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let roles = Roles::of(theme);
    let radius = shape::pill(rect.height());
    ui.painter()
        .rect_filled(rect, radius, paint::colour(roles.surface_container_high));
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        paint::colour(roles.on_surface_variant),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_row_is_accent_and_a_hovered_row_is_a_layer() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        assert_eq!(colours(&theme, false, false), None);
        assert_eq!(colours(&theme, true, false), Some(roles.primary));
        assert_eq!(
            colours(&theme, false, true),
            Some(roles::state_layer(
                roles.surface,
                roles.on_surface,
                State::Hovered
            ))
        );
        assert_eq!(ink(&theme, true), roles.on_primary);
        assert_eq!(ink(&theme, false), roles.on_surface);
    }

    #[test]
    fn a_tile_uses_the_ink_that_reads_on_its_colour() {
        let theme = Theme::default();
        let red = Colour {
            r: 200,
            g: 40,
            b: 40,
        };
        let (fill, content) = tile_colours(&theme, Some(red), Look::ENABLED);
        assert_eq!(fill, red);
        assert_eq!(content, crate::theme::ink(red));
        let hovered = tile_colours(&theme, Some(red), Look::new(State::Hovered));
        assert_eq!(
            hovered.0,
            roles::state_layer(red, crate::theme::ink(red), State::Hovered)
        );
        let neutral = tile_colours(&theme, None, Look::ENABLED);
        let roles = Roles::of(&theme);
        assert_eq!(neutral, (roles.surface_container, roles.on_surface_variant));
    }

    #[test]
    fn a_nav_item_selects_the_primary_container_and_a_disabled_one_dims() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let item = NavItem::new(Icon::Terminal, "Terminal");
        assert_eq!(
            item.colours(&theme, Look::ENABLED),
            (None, roles.on_surface_variant)
        );
        let selected = item.selected(true);
        assert_eq!(
            selected.colours(&theme, Look::ENABLED),
            (Some(roles.primary_container), roles.primary)
        );
        assert_eq!(
            selected.colours(&theme, Look::new(State::Focused)).0,
            Some(roles::state_layer(
                roles.primary_container,
                roles.on_primary_container,
                State::Focused
            ))
        );
        assert_eq!(
            NavItem::new(Icon::Terminal, "Terminal")
                .enabled(false)
                .colours(&theme, Look::disabled()),
            (
                None,
                roles::disabled_content(roles.surface, roles.on_surface_variant)
            )
        );
    }
}
