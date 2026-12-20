//! Elevation levels: when a floating layer gets a soft shadow, and how soft.
//!
//! A shadow is derived from the theme's background, so no colour literal enters the shell.

use egui::{Color32, Shadow};

use crate::colour::Colour;
use crate::theme::Theme;

/// How far the background is taken towards black before the alpha is applied.
const DARKEN: f32 = 0.6;

/// The Material elevation of a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// The shell itself.
    Flat,
    /// Menus, the tab switcher, combo drop-downs.
    One,
    /// The palette, popups and forms, the settings edge, the snackbar, onboarding.
    Two,
    /// A modal dialog.
    Three,
}

impl Level {
    /// How far down the shadow sits, in points.
    pub const fn offset(self) -> f32 {
        match self {
            Level::Flat => 0.0,
            Level::One => 2.0,
            Level::Two => 6.0,
            Level::Three => 10.0,
        }
    }

    /// How wide the blur is, in points.
    pub const fn blur(self) -> f32 {
        match self {
            Level::Flat => 0.0,
            Level::One => 8.0,
            Level::Two => 20.0,
            Level::Three => 28.0,
        }
    }

    /// The alpha of the shadow.
    pub const fn alpha(self) -> f32 {
        match self {
            Level::Flat => 0.0,
            Level::One => 0.28,
            Level::Two => 0.36,
            Level::Three => 0.44,
        }
    }

    /// The egui shadow of this level, or none for a flat surface.
    pub fn shadow(self, theme: &Theme) -> Option<Shadow> {
        if self == Level::Flat {
            return None;
        }
        Some(Shadow {
            offset: [0, self.offset() as i8],
            blur: self.blur() as u8,
            spread: 0,
            color: shadow_colour(theme, self.alpha()),
        })
    }
}

/// The shadow colour: the theme's background darkened and drawn at `alpha`.
pub fn shadow_colour(theme: &Theme, alpha: f32) -> Color32 {
    let colour = theme.ui.bg.blend(Colour::BLACK, DARKEN);
    let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(colour.r, colour.g, colour.b, alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_grow_in_offset_blur_and_alpha() {
        let levels = [Level::Flat, Level::One, Level::Two, Level::Three];
        for pair in levels.windows(2) {
            assert!(pair[0].offset() <= pair[1].offset());
            assert!(pair[0].blur() <= pair[1].blur());
            assert!(pair[0].alpha() <= pair[1].alpha());
        }
        assert!(Level::One.offset() < Level::Two.offset());
        assert!(Level::Two.blur() < Level::Three.blur());
    }

    #[test]
    fn a_flat_surface_has_no_shadow_and_a_raised_one_takes_its_colour_from_the_theme() {
        let theme = Theme::default();
        assert!(Level::Flat.shadow(&theme).is_none());
        let shadow = Level::Two.shadow(&theme).expect("shadow");
        assert_eq!(shadow.offset, [0, 6]);
        assert_eq!(shadow.blur, 20);
        assert_eq!(shadow.spread, 0);
        let expected = shadow_colour(&theme, Level::Two.alpha());
        assert_eq!(shadow.color, expected);
        let dark = theme.ui.bg.blend(Colour::BLACK, DARKEN);
        assert!(dark.r < theme.ui.bg.r || dark.g < theme.ui.bg.g || dark.b < theme.ui.bg.b);
        let channels = shadow.color.to_srgba_unmultiplied();
        assert!(channels[3] > 0);
    }

    #[test]
    fn every_theme_gives_a_valid_shadow_colour() {
        for name in Theme::names() {
            let theme = Theme::builtin(name).expect("theme");
            for level in [Level::One, Level::Two, Level::Three] {
                let shadow = level.shadow(&theme).expect("shadow");
                let [_r, _g, _b, alpha] = shadow.color.to_srgba_unmultiplied();
                assert!(alpha > 0, "{name} {level:?}");
            }
        }
    }
}
