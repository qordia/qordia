//! A token's type and its value, read from the design tokens format and written as CSS: the seven
//! simple types here, the six composite ones in `composite`.

use std::collections::BTreeMap;

use serde_json::Value as Json;

use crate::color::Color;
use crate::composite::{self, Border, Shadow, Stop, Transition, Typography};
use crate::css;

/// A token's type in the design tokens format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TokenType {
    /// `color`.
    Color,
    /// `dimension`: a length in `px` or `rem`.
    Dimension,
    /// `fontFamily`.
    FontFamily,
    /// `fontWeight`.
    FontWeight,
    /// `duration`: a time in `ms` or `s`.
    Duration,
    /// `cubicBezier`: an easing curve.
    CubicBezier,
    /// `number`.
    Number,
    /// `strokeStyle`.
    StrokeStyle,
    /// `border`.
    Border,
    /// `transition`.
    Transition,
    /// `shadow`.
    Shadow,
    /// `gradient`.
    Gradient,
    /// `typography`.
    Typography,
}

impl TokenType {
    const ALL: [Self; 13] = [
        Self::Color,
        Self::Dimension,
        Self::FontFamily,
        Self::FontWeight,
        Self::Duration,
        Self::CubicBezier,
        Self::Number,
        Self::StrokeStyle,
        Self::Border,
        Self::Transition,
        Self::Shadow,
        Self::Gradient,
        Self::Typography,
    ];

    /// Its name in the format, such as `fontFamily`.
    #[must_use]
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Color => "color",
            Self::Dimension => "dimension",
            Self::FontFamily => "fontFamily",
            Self::FontWeight => "fontWeight",
            Self::Duration => "duration",
            Self::CubicBezier => "cubicBezier",
            Self::Number => "number",
            Self::StrokeStyle => "strokeStyle",
            Self::Border => "border",
            Self::Transition => "transition",
            Self::Shadow => "shadow",
            Self::Gradient => "gradient",
            Self::Typography => "typography",
        }
    }

    /// The type named `name`, if the format has one.
    #[must_use]
    pub(crate) fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// A length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dimension {
    value: f64,
    rem: bool,
}

/// A time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Duration {
    value: f64,
    seconds: bool,
}

impl Duration {
    pub(crate) const NONE: Self = Self {
        value: 0.0,
        seconds: false,
    };

    pub(crate) fn css(self) -> String {
        format!("{}{}", self.value, if self.seconds { "s" } else { "ms" })
    }
}

/// A token's value, read and checked.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TokenValue {
    Color(Color),
    /// A CSS system colour, such as `Canvas`, which a colour takes in high contrast.
    SystemColor(&'static str),
    Dimension(Dimension),
    FontFamily(Vec<String>),
    FontWeight(f64),
    Duration(Duration),
    CubicBezier([f64; 4]),
    Number(f64),
    StrokeStyle(String),
    Border(Box<Border>),
    Transition(Transition),
    Shadow(Vec<Shadow>),
    Gradient(Vec<Stop>),
    Typography(Box<Typography>),
}

impl TokenValue {
    /// Reads a value of type `kind`, its aliases already replaced.
    pub(crate) fn parse(kind: TokenType, value: &Json) -> Result<Self, String> {
        Ok(match kind {
            TokenType::Color => Self::Color(Color::parse(value)?),
            TokenType::Dimension => Self::Dimension(dimension(value)?),
            TokenType::FontFamily => Self::FontFamily(font_family(value)?),
            TokenType::FontWeight => Self::FontWeight(font_weight(value)?),
            TokenType::Duration => Self::Duration(duration(value)?),
            TokenType::CubicBezier => Self::CubicBezier(cubic_bezier(value)?),
            TokenType::Number => Self::Number(number(value)?),
            TokenType::StrokeStyle => Self::StrokeStyle(composite::stroke_style(value)?),
            TokenType::Border => Self::Border(Box::new(composite::border(value)?)),
            TokenType::Transition => Self::Transition(composite::transition(value)?),
            TokenType::Shadow => Self::Shadow(composite::shadow(value)?),
            TokenType::Gradient => Self::Gradient(composite::gradient(value)?),
            TokenType::Typography => Self::Typography(Box::new(composite::typography(value)?)),
        })
    }

    /// The value as CSS.
    pub(crate) fn css(&self) -> String {
        match self {
            Self::Color(color) => color.css(),
            Self::SystemColor(name) => (*name).to_owned(),
            Self::Dimension(dimension) => dimension.css(),
            Self::FontFamily(families) => font_family_css(families),
            Self::FontWeight(weight) | Self::Number(weight) => format!("{weight}"),
            Self::Duration(duration) => duration.css(),
            Self::CubicBezier(curve) => curve_css(*curve),
            Self::StrokeStyle(style) => style.clone(),
            Self::Border(border) => border.css(),
            Self::Transition(transition) => transition.css(),
            Self::Shadow(layers) => composite::shadow_css(layers),
            Self::Gradient(stops) => composite::gradient_css(stops),
            Self::Typography(typography) => typography.css(),
        }
    }

    /// Puts before each font family of the value that `renamed` holds, by its name in lower case,
    /// the name there: so the family still stands behind it where that face is missing. CSS
    /// matches families ignoring ASCII case, and so does this.
    pub(crate) fn rename(&mut self, renamed: &BTreeMap<String, String>) {
        let families = match self {
            Self::FontFamily(families) => families,
            Self::Typography(typography) => typography.families_mut(),
            _ => return,
        };
        let named = core::mem::take(families);
        for family in named {
            if let Some(name) = renamed.get(&family.to_ascii_lowercase()) {
                families.push(name.clone());
            }
            families.push(family);
        }
    }

    /// Makes every time of the value 0, for a system that asks for less motion.
    pub(crate) fn still(&mut self) {
        match self {
            Self::Duration(duration) => *duration = Duration::NONE,
            Self::Transition(transition) => *transition = transition.still(),
            _ => {}
        }
    }
}

/// The object's number `value` and its string `unit`, one of `units`.
fn measure<'a>(value: &Json, units: &[&'a str], what: &str) -> Result<(f64, &'a str), String> {
    let wrong = || {
        let units = units.join("` or `");
        format!("a {what} is an object with a number `value` and a `unit` of `{units}`")
    };
    let object = value
        .as_object()
        .filter(|o| o.len() == 2)
        .ok_or_else(wrong)?;
    let number = object
        .get("value")
        .and_then(Json::as_f64)
        .ok_or_else(wrong)?;
    let unit = object
        .get("unit")
        .and_then(Json::as_str)
        .ok_or_else(wrong)?;
    let unit = units.iter().find(|u| **u == unit).ok_or_else(wrong)?;
    Ok((number, unit))
}

pub(crate) fn dimension(value: &Json) -> Result<Dimension, String> {
    let (value, unit) = measure(value, &["px", "rem"], "dimension")?;
    Ok(Dimension {
        value,
        rem: unit == "rem",
    })
}

impl Dimension {
    pub(crate) fn css(self) -> String {
        format!("{}{}", self.value, if self.rem { "rem" } else { "px" })
    }
}

pub(crate) fn duration(value: &Json) -> Result<Duration, String> {
    let (value, unit) = measure(value, &["ms", "s"], "duration")?;
    if value < 0.0 {
        return Err("a duration is not negative".to_owned());
    }
    Ok(Duration {
        value,
        seconds: unit == "s",
    })
}

/// An easing curve in CSS.
pub(crate) fn curve_css([a, b, c, d]: [f64; 4]) -> String {
    format!("cubic-bezier({a}, {b}, {c}, {d})")
}

fn number(value: &Json) -> Result<f64, String> {
    value
        .as_f64()
        .ok_or_else(|| "a number token's value is a number".to_owned())
}

pub(crate) fn font_family(value: &Json) -> Result<Vec<String>, String> {
    let wrong = || "a font family is a name, or a list of names in order of preference".to_owned();
    let names: Vec<String> = match value {
        Json::String(name) => vec![name.clone()],
        Json::Array(names) => names
            .iter()
            .map(|name| name.as_str().map(str::to_owned).ok_or_else(wrong))
            .collect::<Result<_, _>>()?,
        _ => return Err(wrong()),
    };
    if names.is_empty() || names.iter().any(|name| name.trim().is_empty()) {
        return Err(wrong());
    }
    Ok(names)
}

/// The generic families of CSS, which are keywords, never quoted.
const GENERIC: [&str; 13] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "math",
    "emoji",
    "fangsong",
];

pub(crate) fn font_family_css(families: &[String]) -> String {
    let names: Vec<String> = families
        .iter()
        .map(|name| {
            if GENERIC.contains(&name.as_str()) {
                name.clone()
            } else {
                css::string(name)
            }
        })
        .collect();
    names.join(", ")
}

/// The names the format gives weights.
const WEIGHTS: [(&str, u16); 18] = [
    ("thin", 100),
    ("hairline", 100),
    ("extra-light", 200),
    ("ultra-light", 200),
    ("light", 300),
    ("normal", 400),
    ("regular", 400),
    ("book", 400),
    ("medium", 500),
    ("semi-bold", 600),
    ("demi-bold", 600),
    ("bold", 700),
    ("extra-bold", 800),
    ("ultra-bold", 800),
    ("black", 900),
    ("heavy", 900),
    ("extra-black", 950),
    ("ultra-black", 950),
];

pub(crate) fn font_weight(value: &Json) -> Result<f64, String> {
    let named = value
        .as_str()
        .and_then(|name| WEIGHTS.iter().find(|(n, _)| *n == name))
        .map(|(_, weight)| f64::from(*weight));
    named
        .or_else(|| value.as_f64())
        .filter(|weight| (1.0..=1000.0).contains(weight))
        .ok_or_else(|| {
            "a font weight is a number from 1 to 1000, or a name such as `bold`".to_owned()
        })
}

pub(crate) fn cubic_bezier(value: &Json) -> Result<[f64; 4], String> {
    let wrong = || "a cubic Bézier curve is 4 numbers, the first and third from 0 to 1".to_owned();
    let points = value
        .as_array()
        .filter(|p| p.len() == 4)
        .ok_or_else(wrong)?;
    let mut curve = [0.0; 4];
    for (n, (slot, point)) in curve.iter_mut().zip(points).enumerate() {
        let point = point.as_f64().ok_or_else(wrong)?;
        if n % 2 == 0 && !(0.0..=1.0).contains(&point) {
            return Err(wrong());
        }
        *slot = point;
    }
    Ok(curve)
}

#[cfg(test)]
mod tests;
