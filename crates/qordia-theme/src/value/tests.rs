use serde_json::{Value as Json, json};

use super::*;

fn css(kind: TokenType, value: &Json) -> String {
    TokenValue::parse(kind, value).unwrap().css()
}

fn refused(kind: TokenType, value: &Json) -> String {
    TokenValue::parse(kind, value).unwrap_err()
}

fn black() -> Json {
    json!({ "colorSpace": "srgb", "components": [0, 0, 0] })
}

fn px(value: f64) -> Json {
    json!({ "value": value, "unit": "px" })
}

#[test]
fn every_type_has_its_name() {
    for kind in TokenType::ALL {
        assert_eq!(TokenType::parse(kind.name()), Some(kind));
    }
    assert_eq!(TokenType::parse("colour"), None);
}

#[test]
fn simple_values_are_written_as_css() {
    use TokenType::{CubicBezier, Dimension, Duration, FontFamily, FontWeight, Number};
    assert_eq!(
        css(Dimension, &json!({ "value": 1.5, "unit": "rem" })),
        "1.5rem"
    );
    assert_eq!(css(Dimension, &px(-2.0)), "-2px");
    assert_eq!(css(Duration, &json!({ "value": 0.2, "unit": "s" })), "0.2s");
    assert_eq!(css(Number, &json!(1.4)), "1.4");
    assert_eq!(css(FontWeight, &json!("semi-bold")), "600");
    assert_eq!(css(FontWeight, &json!(350)), "350");
    assert_eq!(
        css(CubicBezier, &json!([0.4, -2, 0.6, 3])),
        "cubic-bezier(0.4, -2, 0.6, 3)"
    );
    let families = json!(["Acme \"Sans\"", "system-ui", "sans-serif"]);
    assert_eq!(
        css(FontFamily, &families),
        r#""Acme \"Sans\"", system-ui, sans-serif"#
    );
    assert_eq!(css(FontFamily, &json!("Acme")), r#""Acme""#);
}

#[test]
fn simple_values_of_the_wrong_shape_are_refused() {
    use TokenType::{CubicBezier, Dimension, Duration, FontFamily, FontWeight, Number};
    assert!(refused(Dimension, &json!({ "value": 1, "unit": "em" })).contains("`px` or `rem`"));
    assert!(refused(Dimension, &json!("12px")).contains("dimension"));
    assert!(refused(Dimension, &json!({ "value": 1, "unit": "px", "x": 1 })).contains("dimension"));
    assert!(refused(Duration, &json!({ "value": -1, "unit": "ms" })).contains("not negative"));
    assert!(refused(Number, &json!("1")).contains("number"));
    for weight in [json!(0), json!(1001), json!("heavyish"), json!(true)] {
        assert!(refused(FontWeight, &weight).contains("weight"));
    }
    for curve in [
        json!([0, 0, 0]),
        json!([1.5, 0, 0, 1]),
        json!([0, 0, -0.1, 1]),
        json!([0, 0, 0, "1"]),
    ] {
        assert!(refused(CubicBezier, &curve).contains("Bézier"));
    }
    for family in [json!([]), json!(" "), json!(["A", 1]), json!(3)] {
        assert!(refused(FontFamily, &family).contains("font family"));
    }
}

#[test]
fn composite_values_are_written_as_css() {
    use TokenType::{Border, Gradient, Shadow, StrokeStyle, Transition, Typography};
    let border = json!({ "color": black(), "width": px(1.0), "style": "dashed" });
    assert_eq!(css(Border, &border), "1px dashed #000000");
    let dashes = json!({ "dashArray": [px(2.0)], "lineCap": "round" });
    assert_eq!(css(StrokeStyle, &dashes), "dashed");
    let ms = |value: f64| json!({ "value": value, "unit": "ms" });
    let transition =
        json!({ "duration": ms(200.0), "delay": ms(0.0), "timingFunction": [0, 0, 1, 1] });
    assert_eq!(
        css(Transition, &transition),
        "200ms cubic-bezier(0, 0, 1, 1) 0ms"
    );
    let layer = json!({ "color": black(), "offsetX": px(0.0), "offsetY": px(1.0), "blur": px(2.0), "spread": px(0.0) });
    let inset = json!({ "color": black(), "offsetX": px(1.0), "offsetY": px(1.0), "blur": px(0.0), "spread": px(0.0), "inset": true });
    assert_eq!(css(Shadow, &layer.clone()), "0px 1px 2px 0px #000000");
    assert_eq!(
        css(Shadow, &json!([layer, inset])),
        "0px 1px 2px 0px #000000, inset 1px 1px 0px 0px #000000"
    );
    let stops =
        json!([{ "color": black(), "position": -1 }, { "color": black(), "position": 0.5 }]);
    assert_eq!(css(Gradient, &stops), "#000000 0%, #000000 50%");
    let typography = json!({
        "fontFamily": "Acme", "fontSize": px(14.0), "fontWeight": "bold",
        "letterSpacing": px(0.0), "lineHeight": 1.4
    });
    assert_eq!(css(Typography, &typography), r#"700 14px/1.4 "Acme""#);
}

#[test]
fn composite_values_name_the_field_at_fault() {
    use TokenType::{Border, Gradient, Shadow, StrokeStyle, Transition, Typography};
    let border = json!({ "color": black(), "width": "1px", "style": "solid" });
    assert!(refused(Border, &border).starts_with("`width`:"));
    assert!(refused(Border, &json!({ "color": black() })).contains("`color`, `width`, `style`"));
    assert!(refused(StrokeStyle, &json!("wavy")).contains("stroke style"));
    let caps = json!({ "dashArray": [px(1.0)], "lineCap": "flat" });
    assert!(refused(StrokeStyle, &caps).starts_with("`lineCap`:"));
    let dashes = json!({ "dashArray": [], "lineCap": "round" });
    assert!(refused(StrokeStyle, &dashes).starts_with("`dashArray`:"));
    let transition =
        json!({ "duration": px(1.0), "delay": px(1.0), "timingFunction": [0, 0, 1, 1] });
    assert!(refused(Transition, &transition).starts_with("`duration`:"));
    let inset = json!({ "color": black(), "offsetX": px(0.0), "offsetY": px(0.0), "blur": px(0.0), "spread": px(0.0), "inset": "yes" });
    assert!(refused(Shadow, &inset).starts_with("`inset`:"));
    assert!(refused(Shadow, &json!([])).contains("at least one"));
    assert!(refused(Gradient, &json!([])).contains("list of stops"));
    let stop = json!([{ "color": black(), "position": "0%" }]);
    assert!(refused(Gradient, &stop).starts_with("`position`:"));
    let typography = json!({
        "fontFamily": "Acme", "fontSize": px(14.0), "fontWeight": "bold",
        "letterSpacing": px(0.0), "lineHeight": "1.4"
    });
    assert!(refused(Typography, &typography).starts_with("`lineHeight`:"));
}

#[test]
fn still_values_take_no_time() {
    let still = |kind: TokenType, value: &Json| {
        let mut value = TokenValue::parse(kind, value).unwrap();
        value.still();
        value.css()
    };
    let ms = json!({ "value": 150, "unit": "ms" });
    assert_eq!(still(TokenType::Duration, &ms), "0ms");
    let transition = json!({ "duration": ms, "delay": ms, "timingFunction": [0, 0, 1, 1] });
    assert_eq!(
        still(TokenType::Transition, &transition),
        "0ms cubic-bezier(0, 0, 1, 1) 0ms"
    );
    assert_eq!(still(TokenType::Number, &json!(2)), "2");
    assert_eq!(TokenValue::SystemColor("Canvas").css(), "Canvas");
}

#[test]
fn font_names_cannot_end_their_string_or_a_style_element() {
    let names = json!(["A \"B\" \\ C", "</style><b>", "x\ny"]);
    assert_eq!(
        css(TokenType::FontFamily, &names),
        r#""A \"B\" \\ C", "\3c /style\3e \3c b\3e ", "x\a y""#
    );
}
