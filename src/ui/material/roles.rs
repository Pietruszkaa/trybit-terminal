//! Material colour roles, mapped from the theme's interface tokens.
//!
//! No colour is stored here and no theme token changes: every role is the theme's own
//! colour or a blend of two tokens. A state is a layer of a content colour over a
//! container, as Material defines it.

use crate::colour::Colour;
use crate::theme::{ink, Theme};

/// How far `surface_2` moves towards the text colour for the high surface.
const CONTAINER_HIGH: f32 = 0.06;
/// How far `surface_2` moves towards the text colour for the highest surface.
const CONTAINER_HIGHEST: f32 = 0.10;
/// How far the surface moves towards the accent for a primary container.
const PRIMARY_CONTAINER: f32 = 0.22;
/// The alpha of the backdrop behind onboarding.
pub const SCRIM_ALPHA: f32 = 0.62;
/// The content alpha of a disabled control.
pub const DISABLED_CONTENT: f32 = 0.38;
/// The container alpha of a disabled control.
pub const DISABLED_CONTAINER: f32 = 0.12;

/// The Material colour roles of one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roles {
    pub background: Colour,
    pub surface: Colour,
    /// The fill of the title bar, the rail and the status bar: `surface`, or halfway to
    /// `surface_2` when `surface` equals the terminal background (both white in the light
    /// look), so the bar edge shows against the grid.
    pub bar: Colour,
    pub surface_container: Colour,
    pub surface_container_high: Colour,
    pub surface_container_highest: Colour,
    pub on_surface: Colour,
    pub on_surface_variant: Colour,
    pub outline: Colour,
    pub primary: Colour,
    pub on_primary: Colour,
    pub primary_container: Colour,
    pub on_primary_container: Colour,
    pub error: Colour,
    pub on_error: Colour,
    pub success: Colour,
    pub warning: Colour,
    pub inverse_surface: Colour,
    pub inverse_on_surface: Colour,
    pub scrim: Colour,
}

impl Roles {
    /// Reads the roles of a theme.
    pub fn of(theme: &Theme) -> Self {
        let ui = &theme.ui;
        let bar = if ui.surface == theme.terminal.background {
            ui.surface.mix(ui.surface_2)
        } else {
            ui.surface
        };
        Self {
            background: ui.bg,
            surface: ui.surface,
            bar,
            surface_container: ui.surface_2,
            surface_container_high: ui.surface_2.blend(ui.text, CONTAINER_HIGH),
            surface_container_highest: ui.surface_2.blend(ui.text, CONTAINER_HIGHEST),
            on_surface: ui.text,
            on_surface_variant: ui.text_muted,
            outline: ui.border,
            primary: ui.accent,
            on_primary: ui.accent_contrast,
            primary_container: ui.surface.blend(ui.accent, PRIMARY_CONTAINER),
            on_primary_container: ui.text,
            error: ui.danger,
            on_error: ink(ui.danger),
            success: ui.success,
            warning: ui.warning,
            inverse_surface: ui.text,
            inverse_on_surface: ui.bg,
            scrim: ui.bg,
        }
    }
}

/// The interactive states a control can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Enabled,
    Hovered,
    Focused,
    Pressed,
    Dragged,
}

impl State {
    /// How much of the content colour covers the container in this state.
    pub const fn alpha(self) -> f32 {
        match self {
            State::Enabled => 0.0,
            State::Hovered => 0.08,
            State::Focused => 0.10,
            State::Pressed => 0.10,
            State::Dragged => 0.16,
        }
    }
}

/// A container with the state's layer of the content colour over it.
pub fn state_layer(container: Colour, content: Colour, state: State) -> Colour {
    container.blend(content, state.alpha())
}

/// The content colour of a disabled control over its container.
pub fn disabled_content(container: Colour, content: Colour) -> Colour {
    container.blend(content, DISABLED_CONTENT)
}

/// The container of a disabled control over its surface.
pub fn disabled_container(surface: Colour, on_surface: Colour) -> Colour {
    surface.blend(on_surface, DISABLED_CONTAINER)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_stays_distinct_from_the_grid_and_the_light_bar_takes_a_tone() {
        for name in Theme::names() {
            let theme = Theme::builtin(name).expect("theme");
            let roles = Roles::of(&theme);
            assert!(
                roles.bar != theme.terminal.background,
                "{name}: the bar fill matches the terminal background"
            );
        }
        let light = Theme::builtin("light").expect("light");
        assert_eq!(
            Roles::of(&light).bar,
            light.ui.surface.mix(light.ui.surface_2)
        );
        let dark = Theme::builtin("dark").expect("dark");
        assert_eq!(Roles::of(&dark).bar, dark.ui.surface);
    }

    #[test]
    fn every_theme_maps_to_the_same_roles_as_its_own_tokens() {
        for name in Theme::names() {
            let theme = Theme::builtin(name).expect("theme");
            let roles = Roles::of(&theme);
            assert_eq!(roles.background, theme.ui.bg, "{name}");
            assert_eq!(roles.surface, theme.ui.surface, "{name}");
            assert_eq!(roles.surface_container, theme.ui.surface_2, "{name}");
            assert_eq!(roles.on_surface, theme.ui.text, "{name}");
            assert_eq!(roles.on_surface_variant, theme.ui.text_muted, "{name}");
            assert_eq!(roles.outline, theme.ui.border, "{name}");
            assert_eq!(roles.primary, theme.ui.accent, "{name}");
            assert_eq!(roles.on_primary, theme.ui.accent_contrast, "{name}");
            assert_eq!(roles.error, theme.ui.danger, "{name}");
            assert_eq!(roles.inverse_surface, theme.ui.text, "{name}");
            assert_eq!(roles.inverse_on_surface, theme.ui.bg, "{name}");
            assert_eq!(Roles::of(&theme), roles, "{name}");
        }
    }

    #[test]
    fn states_grow_in_strength_and_none_leaves_the_container_alone() {
        let container = Colour {
            r: 27,
            g: 31,
            b: 38,
        };
        let content = Colour {
            r: 242,
            g: 244,
            b: 247,
        };
        assert_eq!(state_layer(container, content, State::Enabled), container);
        let layers = [
            State::Enabled,
            State::Hovered,
            State::Focused,
            State::Pressed,
            State::Dragged,
        ];
        for pair in layers.windows(2) {
            assert!(pair[0].alpha() <= pair[1].alpha());
        }
        assert_eq!(State::Focused.alpha(), State::Pressed.alpha());
        assert_eq!(
            state_layer(container, content, State::Hovered),
            container.blend(content, 0.08)
        );
    }

    #[test]
    fn disabled_layers_stay_between_the_surface_and_the_content() {
        for name in Theme::names() {
            let theme = Theme::builtin(name).expect("theme");
            let roles = Roles::of(&theme);
            let content = disabled_content(roles.surface, roles.on_surface);
            let container = disabled_container(roles.surface, roles.on_surface);
            assert!((0.0..=1.0).contains(&DISABLED_CONTENT));
            assert!((0.0..=1.0).contains(&DISABLED_CONTAINER));
            assert_eq!(
                content,
                roles.surface.blend(roles.on_surface, DISABLED_CONTENT)
            );
            assert_eq!(
                container,
                roles.surface.blend(roles.on_surface, DISABLED_CONTAINER)
            );
        }
    }
}
