//! Colours of the design tokens Color module 2025.10: the 14 colour spaces, read and checked,
//! written to CSS in their own space, and converted to sRGB for contrast and native chrome by the
//! CSS Color 4 conversions.

use serde_json::{Map, Value};

use crate::matrix::{self, Matrix, Triple};

/// A colour space of the Color module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Space {
    Srgb,
    SrgbLinear,
    Hsl,
    Hwb,
    Lab,
    Lch,
    Oklab,
    Oklch,
    DisplayP3,
    A98Rgb,
    ProphotoRgb,
    Rec2020,
    XyzD65,
    XyzD50,
}

/// The range of a component.
#[derive(Clone, Copy, Debug)]
enum Range {
    Unit,
    Percent,
    Hue,
    Signed,
    Chroma,
}

impl Range {
    fn holds(self, number: f64) -> bool {
        match self {
            Self::Unit => (0.0..=1.0).contains(&number),
            Self::Percent => (0.0..=100.0).contains(&number),
            Self::Hue => (0.0..360.0).contains(&number),
            Self::Signed => number.is_finite(),
            Self::Chroma => number.is_finite() && number >= 0.0,
        }
    }

    const fn text(self) -> &'static str {
        match self {
            Self::Unit => "from 0 to 1",
            Self::Percent => "from 0 to 100",
            Self::Hue => "from 0 up to 360",
            Self::Signed => "any number",
            Self::Chroma => "at least 0",
        }
    }
}

impl Space {
    const ALL: [Self; 14] = [
        Self::Srgb,
        Self::SrgbLinear,
        Self::Hsl,
        Self::Hwb,
        Self::Lab,
        Self::Lch,
        Self::Oklab,
        Self::Oklch,
        Self::DisplayP3,
        Self::A98Rgb,
        Self::ProphotoRgb,
        Self::Rec2020,
        Self::XyzD65,
        Self::XyzD50,
    ];

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Srgb => "srgb",
            Self::SrgbLinear => "srgb-linear",
            Self::Hsl => "hsl",
            Self::Hwb => "hwb",
            Self::Lab => "lab",
            Self::Lch => "lch",
            Self::Oklab => "oklab",
            Self::Oklch => "oklch",
            Self::DisplayP3 => "display-p3",
            Self::A98Rgb => "a98-rgb",
            Self::ProphotoRgb => "prophoto-rgb",
            Self::Rec2020 => "rec2020",
            Self::XyzD65 => "xyz-d65",
            Self::XyzD50 => "xyz-d50",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|space| space.name() == name)
    }

    const fn ranges(self) -> [Range; 3] {
        use Range::{Chroma, Hue, Percent, Signed, Unit};
        match self {
            Self::Hsl | Self::Hwb => [Hue, Percent, Percent],
            Self::Lab => [Percent, Signed, Signed],
            Self::Lch => [Percent, Chroma, Hue],
            Self::Oklab => [Unit, Signed, Signed],
            Self::Oklch => [Unit, Chroma, Hue],
            // The Color module says 0 to 1, but white's Z in D65 is 1.089.
            Self::XyzD65 | Self::XyzD50 => [Chroma, Chroma, Chroma],
            _ => [Unit, Unit, Unit],
        }
    }
}

/// A colour: its space, its components (`None` for `none`) and its alpha.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Color {
    space: Space,
    components: [Option<f64>; 3],
    alpha: f64,
}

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
    pub(crate) const BLACK: Self = Self::gray(0);
    pub(crate) const WHITE: Self = Self::gray(255);

    const fn gray(level: u8) -> Self {
        Self {
            red: level,
            green: level,
            blue: level,
        }
    }

    /// Each channel from 0 to 1.
    pub(crate) fn unit(self) -> Triple {
        [self.red, self.green, self.blue].map(|c| f64::from(c) / 255.0)
    }
}

impl Color {
    /// Reads a colour token's value.
    pub(crate) fn parse(value: &Value) -> Result<Self, String> {
        let object = value
            .as_object()
            .ok_or_else(|| "a colour is an object with `colorSpace` and `components`".to_owned())?;
        if let Some(key) = object
            .keys()
            .find(|k| !matches!(k.as_str(), "colorSpace" | "components" | "alpha" | "hex"))
        {
            return Err(format!("a colour has no `{key}`"));
        }
        let space = object
            .get("colorSpace")
            .and_then(Value::as_str)
            .unwrap_or("");
        let space = Space::parse(space)
            .ok_or_else(|| format!("`{space}` is not a colour space of the Color module"))?;
        let components = components(space, object)?;
        let alpha = match object.get("alpha") {
            None => 1.0,
            Some(alpha) => alpha
                .as_f64()
                .filter(|a| (0.0..=1.0).contains(a))
                .ok_or_else(|| "`alpha` is a number from 0 to 1".to_owned())?,
        };
        hex(object)?;
        Ok(Self {
            space,
            components,
            alpha,
        })
    }

    /// The colour in CSS, in its own space: `#rrggbb` for an opaque sRGB colour.
    pub(crate) fn css(&self) -> String {
        let [a, b, c] = self.components;
        let [a, b, c] = match self.space {
            Space::Hsl | Space::Hwb => [part(a, ""), part(b, "%"), part(c, "%")],
            _ => [part(a, ""), part(b, ""), part(c, "")],
        };
        let alpha = if self.alpha < 1.0 {
            format!(" / {}", self.alpha)
        } else {
            String::new()
        };
        let name = self.space.name();
        match self.space {
            Space::Srgb if alpha.is_empty() => hex_of(self.srgb()),
            Space::Hsl | Space::Hwb | Space::Lab | Space::Lch | Space::Oklab | Space::Oklch => {
                format!("{name}({a} {b} {c}{alpha})")
            }
            _ => format!("color({name} {a} {b} {c}{alpha})"),
        }
    }

    /// The colour in sRGB, each channel from 0 to 1, clipped to the gamut. Alpha is left out.
    pub(crate) fn srgb(&self) -> Triple {
        let [a, b, c] = self.components.map(|part| part.unwrap_or(0.0));
        let encoded = match self.space {
            Space::Srgb => [a, b, c],
            Space::Hsl => hsl([a, b / 100.0, c / 100.0]),
            Space::Hwb => hwb([a, b / 100.0, c / 100.0]),
            space => matrix::encode(matrix::from_xyz(xyz(space, [a, b, c]))),
        };
        encoded.map(|channel| channel.clamp(0.0, 1.0))
    }
}

/// The components of a colour of `space`, each a number in its range or `none`.
fn components(space: Space, object: &Map<String, Value>) -> Result<[Option<f64>; 3], String> {
    let listed = object.get("components").and_then(Value::as_array);
    let wrong = || {
        format!(
            "`components` of a `{}` colour are 3 numbers or `none`",
            space.name()
        )
    };
    let [a, b, c] = listed
        .and_then(|l| <&[Value; 3]>::try_from(l.as_slice()).ok())
        .ok_or_else(wrong)?;
    let mut parts = [None; 3];
    for ((part, value), range) in parts.iter_mut().zip([a, b, c]).zip(space.ranges()) {
        if value.as_str() == Some("none") {
            continue;
        }
        let number = value.as_f64().ok_or_else(wrong)?;
        if !range.holds(number) {
            let (space, range) = (space.name(), range.text());
            return Err(format!(
                "{number} is outside its range in `{space}`: {range}"
            ));
        }
        *part = Some(number);
    }
    Ok(parts)
}

/// Checks `hex`, which is only a fallback: 6 hexadecimal digits after `#`.
fn hex(object: &Map<String, Value>) -> Result<(), String> {
    let Some(hex) = object.get("hex") else {
        return Ok(());
    };
    let digits = hex.as_str().and_then(|h| h.strip_prefix('#'));
    match digits {
        Some(digits) if digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()) => {
            Ok(())
        }
        _ => Err("`hex` is `#` and 6 hexadecimal digits, such as `#0a5bd3`".to_owned()),
    }
}

/// A component in CSS, with `unit`, or `none`.
fn part(component: Option<f64>, unit: &str) -> String {
    component.map_or_else(|| "none".to_owned(), |value| format!("{value}{unit}"))
}

/// `#rrggbb`.
fn hex_of(rgb: Triple) -> String {
    let Srgb8 { red, green, blue } = to_8bit(rgb);
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// Channels from 0 to 1 as 0 to 255.
pub(crate) fn to_8bit(rgb: Triple) -> Srgb8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255 first, so the cast loses nothing"
    )]
    let [red, green, blue] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Srgb8 { red, green, blue }
}

/// CIE XYZ, D65, of a colour given in `space`, other than sRGB, HSL and HWB.
fn xyz(space: Space, [a, b, c]: Triple) -> Triple {
    match space {
        Space::SrgbLinear => matrix::mul(&matrix::SRGB_TO_XYZ, [a, b, c]),
        Space::DisplayP3 => matrix::mul(&matrix::P3_TO_XYZ, matrix::decode([a, b, c])),
        Space::A98Rgb => matrix::mul(&matrix::A98_TO_XYZ, [a, b, c].map(matrix::decode_a98)),
        Space::Rec2020 => matrix::mul(&matrix::REC2020_TO_XYZ, [a, b, c].map(matrix::decode_2020)),
        Space::ProphotoRgb => d50(
            [a, b, c].map(matrix::decode_prophoto),
            &matrix::PROPHOTO_TO_XYZ50,
        ),
        Space::XyzD50 => matrix::mul(&matrix::D50_TO_D65, [a, b, c]),
        Space::Lab => matrix::mul(&matrix::D50_TO_D65, matrix::lab_to_xyz50([a, b, c])),
        Space::Lch => matrix::mul(&matrix::D50_TO_D65, matrix::lab_to_xyz50(polar([a, b, c]))),
        Space::Oklab => matrix::oklab_to_xyz([a, b, c]),
        Space::Oklch => matrix::oklab_to_xyz(polar([a, b, c])),
        Space::XyzD65 | Space::Srgb | Space::Hsl | Space::Hwb => [a, b, c],
    }
}

fn d50(linear: Triple, to_xyz50: &Matrix) -> Triple {
    matrix::mul(&matrix::D50_TO_D65, matrix::mul(to_xyz50, linear))
}

/// Lightness, chroma and hue to lightness and two axes.
fn polar([lightness, chroma, hue]: Triple) -> Triple {
    let (sin, cos) = hue.to_radians().sin_cos();
    [lightness, chroma * cos, chroma * sin]
}

/// HSL, saturation and lightness from 0 to 1, to sRGB.
fn hsl([hue, saturation, lightness]: Triple) -> Triple {
    let amount = saturation * lightness.min(1.0 - lightness);
    let channel = |n: f64| {
        let k = (n + hue / 30.0).rem_euclid(12.0);
        lightness - amount * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    [channel(0.0), channel(8.0), channel(4.0)]
}

/// HWB, whiteness and blackness from 0 to 1, to sRGB.
fn hwb([hue, white, black]: Triple) -> Triple {
    if white + black >= 1.0 {
        let gray = white / (white + black);
        return [gray; 3];
    }
    hsl([hue, 1.0, 0.5]).map(|c| c * (1.0 - white - black) + white)
}

/// The contrast of two sRGB colours, from 1 to 21, as WCAG 2.2 defines it.
pub(crate) fn contrast(first: Triple, second: Triple) -> f64 {
    let (a, b) = (luminance(first), luminance(second));
    let (light, dark) = if a >= b { (a, b) } else { (b, a) };
    (light + 0.05) / (dark + 0.05)
}

/// WCAG 2.2's relative luminance.
fn luminance(rgb: Triple) -> f64 {
    let [r, g, b] = matrix::decode(rgb);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// `top`, with its alpha, over the opaque `bottom`.
pub(crate) fn over(top: &Color, bottom: Triple) -> Triple {
    let alpha = top.alpha;
    let mut out = top.srgb();
    for (channel, under) in out.iter_mut().zip(bottom) {
        *channel = *channel * alpha + under * (1.0 - alpha);
    }
    out
}

#[cfg(test)]
mod tests;
