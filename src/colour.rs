//! One colour, 8 bits per channel, sRGB.
//!
//! This is the only colour type in the program: the theme parses it, the adapter
//! converts its own types to it, and the renderer draws it. It lives outside
//! `emulator` because the theme must not depend on the adapter.

/// One colour, 8 bits per channel, sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Colour {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Colour {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };

    /// The colour as a clear value: 0.0 to 1.0 per channel, opaque, linear.
    pub fn rgba_f64(self) -> [f64; 4] {
        let linear = |c: u8| linear(f64::from(c) / 255.0);
        [linear(self.r), linear(self.g), linear(self.b), 1.0]
    }

    /// The colour as the renderer wants it: 0.0 to 1.0 per channel, opaque, linear.
    ///
    /// The surface and the offscreen target are both sRGB, so the GPU encodes what the
    /// shader writes. The value it writes must be linear, or every colour comes out
    /// lighter than the theme file says: `#1b1f26` written as it is showed as `#5b626c`.
    pub fn rgba(self) -> [f32; 4] {
        let linear = |c: u8| linear(f64::from(c) / 255.0) as f32;
        [linear(self.r), linear(self.g), linear(self.b), 1.0]
    }

    /// Parses `#rrggbb`. The error names the caller's token, not the hex.
    pub fn from_hex(token: &str, text: &str) -> Result<Self, String> {
        let digits = text
            .strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
            .ok_or_else(|| format!("{token}: expected #rrggbb, got {text:?}"))?;
        let channel =
            |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).expect("six hex digits");
        Ok(Self {
            r: channel(0),
            g: channel(2),
            b: channel(4),
        })
    }

    /// The colour as `#rrggbb`, lowercase.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// `self` taken towards `other` by half, per channel.
    pub fn mix(self, other: Self) -> Self {
        let half = |a: u8, b: u8| ((u16::from(a) + u16::from(b)) / 2) as u8;
        Self {
            r: half(self.r, other.r),
            g: half(self.g, other.g),
            b: half(self.b, other.b),
        }
    }

    /// `self` covered by `other` at `alpha`, per channel. Used for the selection
    /// and the cursor, which the theme gives as transparent overlays.
    pub fn blend(self, other: Self, alpha: f32) -> Self {
        let alpha = alpha.clamp(0.0, 1.0);
        let channel =
            |a: u8, b: u8| (f32::from(a) * (1.0 - alpha) + f32::from(b) * alpha).round() as u8;
        Self {
            r: channel(self.r, other.r),
            g: channel(self.g, other.g),
            b: channel(self.b, other.b),
        }
    }
}

/// One sRGB channel of 0.0 to 1.0 taken to linear, as an sRGB target expects.
fn linear(channel: f64) -> f64 {
    if channel <= 0.04045 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        for text in ["#000000", "#FF6B6B", "#14171c"] {
            assert_eq!(
                Colour::from_hex("t", text).unwrap().to_hex(),
                text.to_lowercase()
            );
        }
    }

    #[test]
    fn bad_hex_names_the_token() {
        let err = Colour::from_hex("theme.ui.bg", "#12345").unwrap_err();
        assert!(err.contains("theme.ui.bg"), "{err}");
        assert!(Colour::from_hex("t", "red").is_err());
        assert!(Colour::from_hex("t", "#gg0000").is_err());
    }

    #[test]
    fn mix_is_the_halfway_colour() {
        let a = Colour::from_hex("a", "#000000").unwrap();
        let b = Colour::from_hex("b", "#ffffff").unwrap();
        assert_eq!(
            a.mix(b),
            Colour {
                r: 127,
                g: 127,
                b: 127
            }
        );
        assert_eq!(b.blend(a, 0.0), b);
        assert_eq!(b.blend(a, 1.0), a);
    }
}
