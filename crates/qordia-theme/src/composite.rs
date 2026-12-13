//! The composite types of the design tokens format: stroke style, border, transition, shadow,
//! gradient and typography, read and written as CSS.

use serde_json::{Map, Value as Json};

use crate::color::Color;
use crate::value::{self, Dimension, Duration, TokenType};

/// The object of a composite value, with exactly the fields `fields`.
fn fields<'a>(
    value: &'a Json,
    kind: TokenType,
    fields: &[&str],
) -> Result<&'a Map<String, Json>, String> {
    let wrong = || {
        format!(
            "a {} is an object of `{}`",
            kind.name(),
            fields.join("`, `")
        )
    };
    let object = value.as_object().ok_or_else(wrong)?;
    let exact = object.len() == fields.len() && fields.iter().all(|f| object.contains_key(*f));
    if exact { Ok(object) } else { Err(wrong()) }
}

/// The field `name` of `object`, read by `read`, with the field named in a problem.
fn field<T>(
    object: &Map<String, Json>,
    name: &str,
    read: impl FnOnce(&Json) -> Result<T, String>,
) -> Result<T, String> {
    let value = object.get(name).unwrap_or(&Json::Null);
    read(value).map_err(|problem| format!("`{name}`: {problem}"))
}

const STYLES: [&str; 8] = [
    "solid", "dashed", "dotted", "double", "groove", "ridge", "outset", "inset",
];

/// A stroke style as CSS: its keyword, or `dashed` for a dash pattern, which CSS cannot give.
pub(crate) fn stroke_style(value: &Json) -> Result<String, String> {
    if let Some(style) = value.as_str().filter(|s| STYLES.contains(s)) {
        return Ok(style.to_owned());
    }
    let object =
        fields(value, TokenType::StrokeStyle, &["dashArray", "lineCap"]).map_err(|_| {
            format!(
                "a stroke style is one of `{}`, or an object of `dashArray` and `lineCap`",
                STYLES.join("`, `")
            )
        })?;
    field(object, "dashArray", |dashes| {
        let dashes = dashes.as_array().filter(|d| !d.is_empty());
        let dashes = dashes.ok_or_else(|| "it is a list of dimensions".to_owned())?;
        dashes
            .iter()
            .try_for_each(|dash| value::dimension(dash).map(drop))
    })?;
    field(object, "lineCap", |cap| match cap.as_str() {
        Some("round" | "butt" | "square") => Ok(()),
        _ => Err("it is `round`, `butt` or `square`".to_owned()),
    })?;
    Ok("dashed".to_owned())
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Border {
    color: Color,
    width: Dimension,
    style: String,
}

pub(crate) fn border(value: &Json) -> Result<Border, String> {
    let object = fields(value, TokenType::Border, &["color", "width", "style"])?;
    Ok(Border {
        color: field(object, "color", Color::parse)?,
        width: field(object, "width", value::dimension)?,
        style: field(object, "style", stroke_style)?,
    })
}

impl Border {
    pub(crate) fn css(&self) -> String {
        format!("{} {} {}", self.width.css(), self.style, self.color.css())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transition {
    duration: Duration,
    delay: Duration,
    curve: [f64; 4],
}

pub(crate) fn transition(value: &Json) -> Result<Transition, String> {
    let object = fields(
        value,
        TokenType::Transition,
        &["duration", "delay", "timingFunction"],
    )?;
    Ok(Transition {
        duration: field(object, "duration", value::duration)?,
        delay: field(object, "delay", value::duration)?,
        curve: field(object, "timingFunction", value::cubic_bezier)?,
    })
}

impl Transition {
    pub(crate) fn css(&self) -> String {
        let (duration, delay) = (self.duration.css(), self.delay.css());
        format!("{duration} {} {delay}", value::curve_css(self.curve))
    }

    pub(crate) const fn still(self) -> Self {
        Self {
            duration: Duration::NONE,
            delay: Duration::NONE,
            curve: self.curve,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shadow {
    color: Color,
    offset: [Dimension; 2],
    blur: Dimension,
    spread: Dimension,
    inset: bool,
}

/// A shadow, or a list of shadows, the first on top.
pub(crate) fn shadow(value: &Json) -> Result<Vec<Shadow>, String> {
    let layers = value
        .as_array()
        .map_or_else(|| vec![value], |layers| layers.iter().collect());
    if layers.is_empty() {
        return Err("a shadow is an object, or a list of at least one".to_owned());
    }
    layers.into_iter().map(layer).collect()
}

fn layer(value: &Json) -> Result<Shadow, String> {
    let all = ["color", "offsetX", "offsetY", "blur", "spread", "inset"];
    let inset = value.get("inset").map(Json::as_bool);
    let named = if inset.is_some() { &all[..] } else { &all[..5] };
    let object = fields(value, TokenType::Shadow, named)?;
    Ok(Shadow {
        color: field(object, "color", Color::parse)?,
        offset: [
            field(object, "offsetX", value::dimension)?,
            field(object, "offsetY", value::dimension)?,
        ],
        blur: field(object, "blur", value::dimension)?,
        spread: field(object, "spread", value::dimension)?,
        inset: match inset {
            None => false,
            Some(Some(inset)) => inset,
            Some(None) => return Err("`inset`: it is true or false".to_owned()),
        },
    })
}

pub(crate) fn shadow_css(layers: &[Shadow]) -> String {
    let layers: Vec<String> = layers
        .iter()
        .map(|shadow| {
            let [x, y] = shadow.offset.map(Dimension::css);
            let inset = if shadow.inset { "inset " } else { "" };
            let (blur, spread, color) =
                (shadow.blur.css(), shadow.spread.css(), shadow.color.css());
            format!("{inset}{x} {y} {blur} {spread} {color}")
        })
        .collect();
    layers.join(", ")
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stop {
    color: Color,
    position: f64,
}

/// A gradient's stops, each position clamped to 0 to 1 as the format says.
pub(crate) fn gradient(value: &Json) -> Result<Vec<Stop>, String> {
    let stops = value.as_array().filter(|stops| !stops.is_empty());
    let stops = stops.ok_or_else(|| "a gradient is a list of stops".to_owned())?;
    stops
        .iter()
        .map(|stop| {
            let object = fields(stop, TokenType::Gradient, &["color", "position"])?;
            let position = field(object, "position", |p| {
                p.as_f64().ok_or_else(|| "it is a number".to_owned())
            })?;
            Ok(Stop {
                color: field(object, "color", Color::parse)?,
                position: position.clamp(0.0, 1.0),
            })
        })
        .collect()
}

/// The stops as CSS, for a gradient function such as `linear-gradient(to right, var(--q-…))`.
pub(crate) fn gradient_css(stops: &[Stop]) -> String {
    let stops: Vec<String> = stops
        .iter()
        .map(|stop| format!("{} {}%", stop.color.css(), stop.position * 100.0))
        .collect();
    stops.join(", ")
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Typography {
    families: Vec<String>,
    size: Dimension,
    weight: f64,
    line_height: f64,
}

pub(crate) fn typography(value: &Json) -> Result<Typography, String> {
    let names = [
        "fontFamily",
        "fontSize",
        "fontWeight",
        "letterSpacing",
        "lineHeight",
    ];
    let object = fields(value, TokenType::Typography, &names)?;
    field(object, "letterSpacing", value::dimension)?;
    Ok(Typography {
        families: field(object, "fontFamily", value::font_family)?,
        size: field(object, "fontSize", value::dimension)?,
        weight: field(object, "fontWeight", value::font_weight)?,
        line_height: field(object, "lineHeight", |n| {
            n.as_f64().ok_or_else(|| "it is a number".to_owned())
        })?,
    })
}

impl Typography {
    /// Its font families, which a desk may rename.
    pub(crate) const fn families_mut(&mut self) -> &mut Vec<String> {
        &mut self.families
    }

    /// The `font` shorthand, which has no letter spacing.
    pub(crate) fn css(&self) -> String {
        let family = value::font_family_css(&self.families);
        format!(
            "{} {}/{} {family}",
            self.weight,
            self.size.css(),
            self.line_height
        )
    }
}
