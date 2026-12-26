//! Colours.

/// A colour in sRGB, each channel from 0 to 255, as native chrome takes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Srgb8 {
    /// Red.
    pub red: u8,
    /// Green.
    pub green: u8,
    /// Blue.
    pub blue: u8,
}

impl Srgb8 {
    /// Black.
    pub const BLACK: Self = Self::gray(0);
    /// White.
    pub const WHITE: Self = Self::gray(255);

    /// Each channel from 0 to 1.
    #[must_use]
    pub fn unit(self) -> [f64; 3] {
        [self.red, self.green, self.blue].map(|c| f64::from(c) / 255.0)
    }

    /// The colour whose channels are `rgb`, each from 0 to 1, clamped to that.
    #[must_use]
    pub fn from_unit(rgb: [f64; 3]) -> Self {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=255 first, so the cast loses nothing"
        )]
        let [red, green, blue] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
        Self { red, green, blue }
    }

    /// The grey of `level`, from 0 for black to 255 for white.
    #[must_use]
    pub const fn gray(level: u8) -> Self {
        Self {
            red: level,
            green: level,
            blue: level,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn channels_beyond_0_to_1_are_clamped() {
        let rgb = Srgb8::from_unit([2.0, -1.0, 0.5]);
        assert_eq!((rgb.red, rgb.green, rgb.blue), (255, 0, 128));
    }

    proptest! {
        #[test]
        fn a_colour_comes_back_from_its_fractions(red: u8, green: u8, blue: u8) {
            let rgb = Srgb8 { red, green, blue };
            prop_assert_eq!(Srgb8::from_unit(rgb.unit()), rgb);
        }
    }
}
