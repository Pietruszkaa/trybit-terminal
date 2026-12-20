//! The spacing steps and the control heights.

/// A small gap.
pub const SM: f32 = 8.0;
/// A medium gap, and one horizontal control padding.
pub const MD: f32 = 12.0;
/// A wide gap, the horizontal button padding and the base of the slider width.
pub const LG: f32 = 16.0;

/// A compact button or field.
pub const CONTROL_COMPACT: f32 = 28.0;
/// A standard button or field.
pub const CONTROL: f32 = 32.0;
/// A settings row.
pub const ROW: f32 = 36.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_and_heights_grow_in_order() {
        const {
            assert!(SM < MD && MD < LG);
            assert!(CONTROL_COMPACT < CONTROL && CONTROL < ROW);
        }
    }
}
