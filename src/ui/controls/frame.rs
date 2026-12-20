//! The rounded surfaces that sit over the shell: cards, menus, popups and dialogs.

use egui::{Frame, Margin, Stroke};

use crate::theme::Theme;
use crate::ui::material::elev::Level;
use crate::ui::material::roles::Roles;
use crate::ui::material::{shape, space};

use super::paint;

/// Sets a frame's shadow from an elevation level.
fn raised(mut frame: Frame, theme: &Theme, level: Level) -> Frame {
    frame.shadow = level.shadow(theme).unwrap_or_default();
    frame
}

/// The base surface of a floating layer: the high surface, an outline and a corner.
fn surface(theme: &Theme, corner: u8) -> Frame {
    let roles = Roles::of(theme);
    Frame::new()
        .fill(paint::colour(roles.surface_container_high))
        .stroke(Stroke::new(1.0_f32, paint::colour(roles.outline)))
        .corner_radius(shape::radius(corner))
}

/// A card: a surface container with the medium corner and the first shadow.
pub fn card(theme: &Theme) -> Frame {
    let roles = Roles::of(theme);
    let frame = Frame::new()
        .fill(paint::colour(roles.surface_container))
        .stroke(Stroke::new(1.0_f32, paint::colour(roles.outline)))
        .corner_radius(shape::radius(shape::MEDIUM))
        .inner_margin(Margin::same(space::LG as i8));
    raised(frame, theme, Level::One)
}

/// The walkthrough card: the card surface, the extra-large corner and the second shadow.
pub fn onboarding(theme: &Theme) -> Frame {
    let mut frame = card(theme)
        .corner_radius(shape::radius(shape::EXTRA_LARGE))
        .inner_margin(Margin::same(space::LG as i8));
    frame.shadow = Level::Two.shadow(theme).unwrap_or_default();
    frame
}

/// A menu: the medium corner, a compact margin and the first shadow.
pub fn menu(theme: &Theme) -> Frame {
    let frame = surface(theme, shape::MEDIUM).inner_margin(Margin::same(space::SM as i8));
    raised(frame, theme, Level::One)
}

/// A popup or form: the high surface, the large corner and the second shadow.
pub fn popup(theme: &Theme) -> Frame {
    let frame = surface(theme, shape::LARGE).inner_margin(Margin::same(space::MD as i8));
    raised(frame, theme, Level::Two)
}

/// A modal dialog: the popup surface with the third shadow and a wider margin.
pub fn dialog(theme: &Theme) -> Frame {
    let frame = surface(theme, shape::LARGE).inner_margin(Margin::same(space::LG as i8));
    raised(frame, theme, Level::Three)
}

/// The snackbar: the inverse surface, the small corner and the second shadow.
pub fn snackbar(theme: &Theme) -> Frame {
    let roles = Roles::of(theme);
    let frame = Frame::new()
        .fill(paint::colour(roles.inverse_surface))
        .corner_radius(shape::radius(shape::SMALL))
        .inner_margin(Margin::symmetric(space::LG as i8, (space::SM as i8) + 2));
    raised(frame, theme, Level::Two)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shadow(theme: &Theme, level: Level) -> egui::Shadow {
        level.shadow(theme).expect("a raised level has a shadow")
    }

    #[test]
    fn each_surface_takes_its_level_and_its_shape_from_the_rules() {
        let theme = Theme::default();
        let roles = Roles::of(&theme);
        let card = card(&theme);
        assert_eq!(card.fill, paint::colour(roles.surface_container));
        assert_eq!(card.corner_radius, shape::radius(shape::MEDIUM));
        assert_eq!(card.shadow, shadow(&theme, Level::One));
        for (name, frame, corner, level) in [
            ("menu", menu(&theme), shape::MEDIUM, Level::One),
            ("popup", popup(&theme), shape::LARGE, Level::Two),
            ("dialog", dialog(&theme), shape::LARGE, Level::Three),
        ] {
            assert_eq!(
                frame.fill,
                paint::colour(roles.surface_container_high),
                "{name}"
            );
            assert_eq!(frame.corner_radius, shape::radius(corner), "{name}");
            assert_eq!(frame.shadow, shadow(&theme, level), "{name}");
        }
        let walkthrough = onboarding(&theme);
        assert_eq!(walkthrough.fill, paint::colour(roles.surface_container));
        assert_eq!(walkthrough.corner_radius, shape::radius(shape::EXTRA_LARGE));
        assert_eq!(walkthrough.shadow, shadow(&theme, Level::Two));
        let snack = snackbar(&theme);
        assert_eq!(snack.fill, paint::colour(roles.inverse_surface));
        assert_eq!(snack.corner_radius, shape::radius(shape::SMALL));
        assert_eq!(snack.shadow, shadow(&theme, Level::Two));
    }

    #[test]
    fn every_theme_gives_every_surface_a_shadow() {
        for name in Theme::names() {
            let theme = Theme::builtin(name).expect("theme");
            for frame in [
                card(&theme),
                onboarding(&theme),
                menu(&theme),
                popup(&theme),
                dialog(&theme),
                snackbar(&theme),
            ] {
                assert_ne!(frame.shadow, egui::Shadow::default(), "{name}");
            }
        }
    }
}
