//! Motion times and the ease-out curve every shell animation uses.

/// A short state change, in milliseconds.
pub const SHORT_MS: u32 = 120;
/// A popup, menu or card change, in milliseconds.
pub const MEDIUM_MS: u32 = 200;
/// The settings slide, in milliseconds.
pub const LONG_MS: u32 = 240;

/// A short state change, in seconds.
pub const SHORT: f32 = SHORT_MS as f32 / 1000.0;
/// A popup, menu or card change, in seconds.
pub const MEDIUM: f32 = MEDIUM_MS as f32 / 1000.0;
/// The settings slide, in seconds.
pub const LONG: f32 = LONG_MS as f32 / 1000.0;

/// The ease-out curve, `cubic-bezier(0.2, 0, 0, 1)`, for a progress of 0 to 1.
///
/// The x axis is solved for the curve's own parameter with a short bisection, so the
/// result is exact enough for a frame and uses no crate of its own.
pub fn ease_out(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let mut low = 0.0_f32;
    let mut high = 1.0_f32;
    let mut u = t;
    for _ in 0..24 {
        let x = curve(u, 0.2, 0.0);
        if x < t {
            low = u;
        } else {
            high = u;
        }
        u = (low + high) / 2.0;
    }
    curve(u, 0.0, 1.0)
}

/// One coordinate of a cubic Bezier from 0 to 1 with the two inner control points.
fn curve(u: f32, p1: f32, p2: f32) -> f32 {
    let m = 1.0 - u;
    3.0 * m * m * u * p1 + 3.0 * m * u * u * p2 + u * u * u
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_grow_from_short_to_long() {
        const {
            assert!(SHORT_MS < MEDIUM_MS && MEDIUM_MS < LONG_MS);
        }
        assert!((SHORT - 0.120).abs() < 1e-6);
        assert!((MEDIUM - 0.200).abs() < 1e-6);
        assert!((LONG - 0.240).abs() < 1e-6);
    }

    #[test]
    fn the_curve_starts_fast_and_finishes_at_one() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert!(ease_out(0.5) > 0.5, "an ease-out is ahead at half time");
        let mut last = 0.0;
        for step in 1..=100 {
            let value = ease_out(step as f32 / 100.0);
            assert!(value >= last, "the curve never goes back");
            last = value;
        }
    }
}
