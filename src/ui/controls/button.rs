//! Text buttons in five kinds and square icon buttons.

use egui::{Align2, Response, Stroke, StrokeKind, Ui, Vec2};

use crate::colour::Colour;
use crate::theme::Theme;
use crate::ui::icons::Icon;
use crate::ui::material::roles::{self, Roles, State};
use crate::ui::material::{shape, space, type_scale};

use super::paint;
use super::state::Look;

/// The five Material button kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The main action: an accent fill with contrasting ink.
    Filled,
    /// A secondary action: a soft primary container.
    Tonal,
    /// A quiet action with an outline.
    Outlined,
    /// The quietest action: ink only.
    Text,
    /// A destructive action: an error fill.
    Danger,
}

/// The fill and icon ink of an icon button with `danger` and `selected` flags, in one look.
/// A `None` fill is transparent, and the state layer of the ink covers what is below.
pub fn icon_colours(
    theme: &Theme,
    danger: bool,
    selected: bool,
    look: Look,
) -> (Option<Colour>, Colour) {
    let roles = Roles::of(theme);
    let active = matches!(look.state, State::Hovered | State::Pressed | State::Dragged);
    let (container, content) = if danger && active {
        (Some(roles.error), roles.on_error)
    } else if selected {
        (Some(roles.primary_container), roles.primary)
    } else {
        let content = if look.state == State::Enabled {
            roles.on_surface_variant
        } else {
            roles.on_surface
        };
        (None, content)
    };
    if look.disabled {
        let fill = selected.then(|| roles::disabled_container(roles.surface, roles.on_surface));
        return (fill, look.ink(theme, content));
    }
    let fill = container.map(|base| roles::state_layer(base, content, look.state));
    (fill, content)
}

/// The fill, ink and border of a button in one look. A `None` fill is transparent.
pub fn colours(theme: &Theme, kind: Kind, look: Look) -> (Option<Colour>, Colour, Option<Colour>) {
    let roles = Roles::of(theme);
    let (container, content, border) = match kind {
        Kind::Filled => (Some(roles.primary), roles.on_primary, None),
        Kind::Tonal => (
            Some(roles.primary_container),
            roles.on_primary_container,
            None,
        ),
        Kind::Outlined => (None, roles.primary, Some(roles.outline)),
        Kind::Text => (None, roles.primary, None),
        Kind::Danger => (Some(roles.error), roles.on_error, None),
    };
    if look.disabled {
        let fill = container.map(|_| roles::disabled_container(roles.surface, roles.on_surface));
        let ink = match fill {
            Some(fill) => roles::disabled_content(fill, content),
            None => roles::disabled_content(roles.surface, content),
        };
        let border = border.map(|edge| roles::disabled_content(roles.surface, edge));
        return (fill, ink, border);
    }
    let fill = container.map(|base| roles::state_layer(base, content, look.state));
    (fill, content, border)
}

/// A text button. Add it with `.show(ui, theme)`.
#[derive(Debug, Clone, Copy)]
pub struct Button<'a> {
    label: &'a str,
    kind: Kind,
    enabled: bool,
}

impl<'a> Button<'a> {
    /// A filled button with the standard 32 pt height.
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            kind: Kind::Filled,
            enabled: true,
        }
    }

    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draws the button and answers its response.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let style = type_scale::Style::LabelLarge;
        let galley = ui.painter().layout_no_wrap(
            self.label.to_owned(),
            style.font(),
            paint::colour(theme.ui.text),
        );
        let width = (galley.size().x + 2.0 * space::LG).max(space::CONTROL);
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(width, space::CONTROL), paint::sense(self.enabled));
        let response = paint::hand(response, self.enabled);
        let look = Look::of(&response, self.enabled);
        let (fill, content, border) = colours(theme, self.kind, look);
        let painter = ui.painter();
        let radius = shape::radius(shape::SMALL);
        paint::surface(painter, rect, radius, fill, content, look);
        if let Some(border) = border {
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0_f32, paint::colour(border)),
                StrokeKind::Inside,
            );
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            self.label,
            style.font(),
            paint::colour(content),
        );
        if response.has_focus() && self.enabled {
            paint::focus_ring(painter, rect, radius, theme);
        }
        response
    }
}

/// A square button with an icon only.
#[derive(Debug, Clone, Copy)]
pub struct IconButton {
    icon: Icon,
    size: f32,
    danger: bool,
    selected: bool,
    enabled: bool,
    hover_fill: bool,
}

impl IconButton {
    /// A 28 pt icon button in the quiet style.
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            size: space::CONTROL_COMPACT,
            danger: false,
            selected: false,
            enabled: true,
            hover_fill: false,
        }
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// A destructive button: it takes the error fill while hovered or pressed.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    pub fn enabled(mut self, on: bool) -> Self {
        self.enabled = on;
        self
    }

    /// Gives the button a light container while the pointer is on it, so a quiet icon
    /// still shows that it answers a press.
    pub fn hover_fill(mut self, on: bool) -> Self {
        self.hover_fill = on;
        self
    }

    /// The fill and the icon ink of one look. A `None` fill is transparent.
    pub fn colours(&self, theme: &Theme, look: Look) -> (Option<Colour>, Colour) {
        icon_colours(theme, self.danger, self.selected, look)
    }

    /// Draws the button and answers its response.
    pub fn show(self, ui: &mut Ui, theme: &Theme) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(Vec2::splat(self.size), paint::sense(self.enabled));
        let response = paint::hand(response, self.enabled);
        let look = Look::of(&response, self.enabled);
        let (fill, content) = if self.hover_fill
            && !look.disabled
            && !self.danger
            && !self.selected
            && matches!(look.state, State::Hovered | State::Pressed)
        {
            let roles = Roles::of(theme);
            (
                Some(roles::state_layer(
                    roles.surface_container_highest,
                    roles.on_surface,
                    look.state,
                )),
                roles.on_surface,
            )
        } else {
            self.colours(theme, look)
        };
        let painter = ui.painter();
        let radius = shape::radius(shape::SMALL);
        paint::surface(painter, rect, radius, fill, content, look);
        let boxed =
            egui::Rect::from_center_size(rect.center(), Vec2::splat((self.size * 0.48).min(20.0)));
        painter.extend(self.icon.shapes(boxed, paint::colour(content)));
        if response.has_focus() && self.enabled {
            paint::focus_ring(painter, rect, radius, theme);
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_uses_its_own_roles() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let look = Look::ENABLED;
        assert_eq!(
            colours(&theme, Kind::Filled, look),
            (Some(roles.primary), roles.on_primary, None)
        );
        assert_eq!(
            colours(&theme, Kind::Tonal, look),
            (
                Some(roles.primary_container),
                roles.on_primary_container,
                None
            )
        );
        assert_eq!(
            colours(&theme, Kind::Outlined, look),
            (None, roles.primary, Some(roles.outline))
        );
        assert_eq!(
            colours(&theme, Kind::Text, look),
            (None, roles.primary, None)
        );
        assert_eq!(
            colours(&theme, Kind::Danger, look),
            (Some(roles.error), roles.on_error, None)
        );
    }

    #[test]
    fn a_hovered_filled_button_layers_its_ink_over_the_fill() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let (fill, ink, _) = colours(&theme, Kind::Filled, Look::new(State::Hovered));
        assert_eq!(
            fill,
            Some(roles::state_layer(
                roles.primary,
                roles.on_primary,
                State::Hovered
            ))
        );
        assert_eq!(ink, roles.on_primary);
    }

    #[test]
    fn a_disabled_button_has_no_state_layer_and_dims_its_ink() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let hover = colours(&theme, Kind::Text, Look::new(State::Hovered));
        assert_eq!(hover, (None, roles.primary, None));
        let disabled = colours(&theme, Kind::Text, Look::disabled());
        assert_eq!(
            disabled,
            (
                None,
                roles::disabled_content(roles.surface, roles.primary),
                None
            )
        );
    }

    #[test]
    fn an_icon_button_selects_danger_and_selected_fills() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let quiet = IconButton::new(Icon::Settings);
        assert_eq!(
            quiet.colours(&theme, Look::ENABLED),
            (None, roles.on_surface_variant)
        );
        assert_eq!(
            quiet.colours(&theme, Look::new(State::Hovered)),
            (None, roles.on_surface)
        );
        let selected = quiet.selected(true);
        assert_eq!(
            selected.colours(&theme, Look::ENABLED),
            (Some(roles.primary_container), roles.primary)
        );
        let danger = IconButton::new(Icon::Close).danger();
        assert_eq!(
            danger.colours(&theme, Look::new(State::Hovered)),
            (
                Some(roles::state_layer(
                    roles.error,
                    roles.on_error,
                    State::Hovered
                )),
                roles.on_error
            )
        );
        assert_eq!(
            danger.colours(&theme, Look::ENABLED),
            (None, roles.on_surface_variant)
        );
    }
}
