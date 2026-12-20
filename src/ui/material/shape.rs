//! Corner sizes, in logical points.

use egui::CornerRadius;

/// Badges and small tags.
pub const EXTRA_SMALL: u8 = 4;
/// Buttons, icon buttons, fields, settings rows, list rows, the snackbar.
pub const SMALL: u8 = 8;
/// Cards, menus, the switcher, sidebar tiles, combo boxes.
pub const MEDIUM: u8 = 12;
/// Popups, the palette, the forms, the profile and snippet popups.
pub const LARGE: u8 = 16;
/// The onboarding card.
pub const EXTRA_LARGE: u8 = 28;
/// A pill: as round as egui draws with `CornerRadius::same`.
pub const FULL: u8 = 127;

/// The egui corner value of a shape token.
pub const fn radius(token: u8) -> CornerRadius {
    CornerRadius::same(token)
}

/// The pill shape of a rectangle that is `height` points tall.
pub fn pill(height: f32) -> CornerRadius {
    CornerRadius::same((height / 2.0).clamp(0.0, f32::from(FULL)) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shape_tokens_grow_in_order() {
        const {
            assert!(EXTRA_SMALL < SMALL && SMALL < MEDIUM && MEDIUM < LARGE && LARGE < EXTRA_LARGE);
        }
        assert_eq!(radius(SMALL), CornerRadius::same(8));
    }

    #[test]
    fn a_pill_is_half_its_height_and_stops_at_full() {
        assert_eq!(pill(28.0), CornerRadius::same(14));
        assert_eq!(pill(30.0), CornerRadius::same(15));
        assert_eq!(pill(500.0), CornerRadius::same(FULL));
    }
}
