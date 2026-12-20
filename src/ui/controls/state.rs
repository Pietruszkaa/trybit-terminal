//! The state a control paints from: one look per frame, read from an egui response.

use egui::Response;

use crate::colour::Colour;
use crate::theme::Theme;
use crate::ui::material::roles::{self, Roles, State};

/// The look of one control for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub state: State,
    pub disabled: bool,
}

impl Look {
    /// The resting, enabled look.
    pub const ENABLED: Self = Self {
        state: State::Enabled,
        disabled: false,
    };

    /// The enabled look with a state.
    pub fn new(state: State) -> Self {
        Self {
            state,
            disabled: false,
        }
    }

    /// The disabled look.
    pub fn disabled() -> Self {
        Self {
            state: State::Enabled,
            disabled: true,
        }
    }

    /// Reads the look of a control from its response. A disabled control never shows a
    /// hover, press or focus state.
    pub fn of(response: &Response, enabled: bool) -> Self {
        if !enabled {
            return Self::disabled();
        }
        let state = if response.dragged() {
            State::Dragged
        } else if response.is_pointer_button_down_on() {
            State::Pressed
        } else if response.has_focus() {
            State::Focused
        } else if response.hovered() {
            State::Hovered
        } else {
            State::Enabled
        };
        Self::new(state)
    }

    /// The ink of a transparent control: a disabled one is dimmed over the surface.
    pub fn ink(self, theme: &Theme, content: Colour) -> Colour {
        if self.disabled {
            roles::disabled_content(Roles::of(theme).surface, content)
        } else {
            content
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_resting_look_is_enabled_and_a_disabled_one_is_not_selectable() {
        assert_eq!(Look::ENABLED, Look::new(State::Enabled));
        const {
            assert!(!Look::ENABLED.disabled);
        }
        assert!(Look::disabled().disabled);
        assert_eq!(Look::disabled().state, State::Enabled);
    }

    #[test]
    fn a_disabled_ink_is_dimmed_over_the_surface() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        assert_eq!(Look::ENABLED.ink(&theme, roles.primary), roles.primary);
        assert_eq!(
            Look::disabled().ink(&theme, roles.primary),
            roles::disabled_content(roles.surface, roles.primary)
        );
    }
}
