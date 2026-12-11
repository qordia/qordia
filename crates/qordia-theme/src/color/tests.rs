use serde_json::json;

use super::*;

fn color(space: &str, components: [serde_json::Value; 3]) -> Result<Color, String> {
    let [a, b, c] = components;
    Color::parse(&json!({ "colorSpace": space, "components": [a, b, c] }))
}

fn near(actual: Triple, expected: Triple) {
    for (a, e) in actual.into_iter().zip(expected) {
        assert!((a - e).abs() < 0.002, "{actual:?} is not {expected:?}");
    }
}

#[test]
fn every_space_reads_and_writes_as_css() {
    let cases = [
        ("srgb", json!([0.0392, 0.3569, 0.8275]), "#0a5bd3"),
        ("srgb-linear", json!([1, 0, 0]), "color(srgb-linear 1 0 0)"),
        ("hsl", json!([210, 50, "none"]), "hsl(210 50% none)"),
        ("hwb", json!([0, 0, 0]), "hwb(0 0% 0%)"),
        (
            "lab",
            json!([54.29, 80.82, 69.88]),
            "lab(54.29 80.82 69.88)",
        ),
        (
            "lch",
            json!([54.29, 106.84, 40.85]),
            "lch(54.29 106.84 40.85)",
        ),
        (
            "oklab",
            json!([0.628, 0.2249, 0.1258]),
            "oklab(0.628 0.2249 0.1258)",
        ),
        (
            "oklch",
            json!([0.628, 0.2577, 29.23]),
            "oklch(0.628 0.2577 29.23)",
        ),
        ("display-p3", json!([1, 0, 0]), "color(display-p3 1 0 0)"),
        ("a98-rgb", json!([1, 0, 0]), "color(a98-rgb 1 0 0)"),
        (
            "prophoto-rgb",
            json!([1, 0, 0]),
            "color(prophoto-rgb 1 0 0)",
        ),
        ("rec2020", json!([1, 0, 0]), "color(rec2020 1 0 0)"),
        (
            "xyz-d65",
            json!([0.9505, 1, 1.089]),
            "color(xyz-d65 0.9505 1 1.089)",
        ),
        (
            "xyz-d50",
            json!([0.9642, 1, 0.8251]),
            "color(xyz-d50 0.9642 1 0.8251)",
        ),
    ];
    assert_eq!(cases.len(), Space::ALL.len());
    for (space, components, css) in cases {
        let value = json!({ "colorSpace": space, "components": components });
        assert_eq!(Color::parse(&value).unwrap().css(), css, "{space}");
    }
}

#[test]
fn alpha_is_written_after_a_slash() {
    let value = json!({ "colorSpace": "srgb", "components": [0, 0, 0], "alpha": 0.5 });
    assert_eq!(
        Color::parse(&value).unwrap().css(),
        "color(srgb 0 0 0 / 0.5)"
    );
    let value = json!({ "colorSpace": "oklch", "components": [0.5, 0.1, 20], "alpha": 0.25 });
    assert_eq!(
        Color::parse(&value).unwrap().css(),
        "oklch(0.5 0.1 20 / 0.25)"
    );
}

#[test]
fn every_space_converts_to_srgb() {
    let red = [1.0, 0.0, 0.0];
    let cases = [
        ("srgb", [1.0, 0.0, 0.0], red),
        ("srgb-linear", [1.0, 0.0, 0.0], red),
        ("hsl", [0.0, 100.0, 50.0], red),
        ("hsl", [120.0, 100.0, 25.0], [0.0, 0.5, 0.0]),
        ("hwb", [0.0, 0.0, 0.0], red),
        ("hwb", [0.0, 60.0, 60.0], [0.5; 3]),
        ("lab", [54.29, 80.82, 69.88], red),
        ("lch", [54.29, 106.84, 40.85], red),
        ("oklab", [0.628, 0.2249, 0.1258], red),
        ("oklch", [0.628, 0.2577, 29.23], red),
        ("xyz-d65", [0.9505, 1.0, 1.089], [1.0; 3]),
        ("xyz-d50", [0.9642, 1.0, 0.8251], [1.0; 3]),
    ];
    for (space, components, expected) in cases {
        near(
            color(space, components.map(|c| json!(c))).unwrap().srgb(),
            expected,
        );
    }
    // Red in a wide gamut lies outside sRGB, so it is clipped there.
    for space in ["display-p3", "a98-rgb", "prophoto-rgb", "rec2020"] {
        let rgb = color(space, [json!(1), json!(0), json!(0)]).unwrap().srgb();
        let [red, _, blue] = rgb;
        assert!(
            (red - 1.0).abs() < 0.002 && blue.abs() < 0.002,
            "{space}: {rgb:?}"
        );
        let gray = color(space, [json!(0.5), json!(0.5), json!(0.5)])
            .unwrap()
            .srgb();
        assert!(
            (gray[0] - gray[1]).abs() < 0.01 && gray[0] > 0.3,
            "{space}: {gray:?}"
        );
    }
}

#[test]
fn none_counts_as_zero_when_converted() {
    let none = color("srgb", [json!("none"), json!(1), json!(0)]).unwrap();
    near(none.srgb(), [0.0, 1.0, 0.0]);
    assert_eq!(none.css(), "#00ff00");
}

#[test]
fn components_outside_their_range_are_refused() {
    let cases = [
        ("srgb", [json!(1.5), json!(0), json!(0)], "from 0 to 1"),
        ("hsl", [json!(360), json!(0), json!(0)], "from 0 up to 360"),
        ("hsl", [json!(0), json!(101), json!(0)], "from 0 to 100"),
        ("lch", [json!(50), json!(-1), json!(0)], "at least 0"),
        ("oklab", [json!(2), json!(0), json!(0)], "from 0 to 1"),
    ];
    for (space, components, range) in cases {
        let problem = color(space, components).unwrap_err();
        assert!(problem.contains(range), "{space}: {problem}");
    }
    assert!(color("lab", [json!(50), json!(-300), json!(300)]).is_ok());
}

#[test]
fn malformed_colours_are_refused() {
    let cases = [
        json!("#ffffff"),
        json!({ "colorSpace": "cmyk", "components": [0, 0, 0] }),
        json!({ "colorSpace": "srgb", "components": [0, 0] }),
        json!({ "colorSpace": "srgb", "components": [0, 0, "zero"] }),
        json!({ "colorSpace": "srgb", "components": [0, 0, 0], "alpha": 2 }),
        json!({ "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#fff" }),
        json!({ "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#gggggg" }),
        json!({ "colorSpace": "srgb", "components": [0, 0, 0], "model": "rgb" }),
    ];
    for case in cases {
        assert!(Color::parse(&case).is_err(), "{case}");
    }
    let hex = json!({ "colorSpace": "srgb", "components": [0, 0, 0], "hex": "#000000" });
    assert!(Color::parse(&hex).is_ok());
}

#[test]
fn contrast_follows_wcag() {
    let ratio = contrast([1.0; 3], [0.0; 3]);
    assert!((ratio - 21.0).abs() < 1e-9);
    assert!((contrast([0.5; 3], [0.5; 3]) - 1.0).abs() < 1e-9);
    // #767676 on white is the classic 4.54:1.
    let gray = f64::from(0x76_u8) / 255.0;
    assert!((contrast([gray; 3], [1.0; 3]) - 4.54).abs() < 0.01);
}

#[test]
fn colours_with_alpha_are_laid_over_what_is_under() {
    let half =
        Color::parse(&json!({ "colorSpace": "srgb", "components": [0, 0, 0], "alpha": 0.5 }));
    near(over(&half.unwrap(), [1.0; 3]), [0.5; 3]);
    let opaque = color("srgb", [json!(1), json!(1), json!(1)]).unwrap();
    near(over(&opaque, [0.0; 3]), [1.0; 3]);
    assert_eq!(to_8bit(opaque.srgb()), Srgb8::WHITE);
    assert_eq!(Srgb8::WHITE.unit(), [1.0; 3]);
    assert_eq!(
        to_8bit([2.0, -1.0, 0.5]),
        Srgb8 {
            red: 255,
            green: 0,
            blue: 128
        }
    );
}

proptest::proptest! {
    #[test]
    fn contrast_is_symmetric_and_from_1_to_21(a in proptest::array::uniform3(0.0..=1.0_f64), b in proptest::array::uniform3(0.0..=1.0_f64)) {
        let ratio = contrast(a, b);
        proptest::prop_assert!((1.0..=21.0 + 1e-9).contains(&ratio));
        proptest::prop_assert!((ratio - contrast(b, a)).abs() < 1e-9);
    }

    #[test]
    fn every_colour_converts_into_srgb_s_range(
        space in proptest::sample::select(Space::ALL.to_vec()),
        unit in proptest::array::uniform3(0.0..1.0_f64),
    ) {
        // Scale each component into its range: hues up to 360, percentages up to 100, axes signed.
        let components: Vec<f64> = unit
            .iter()
            .zip(space.ranges())
            .map(|(u, range)| match range {
                Range::Hue => u * 359.0,
                Range::Percent => u * 100.0,
                Range::Signed => u * 2.0 - 1.0,
                Range::Unit | Range::Chroma => *u,
            })
            .collect();
        let color = Color::parse(&json!({ "colorSpace": space.name(), "components": components })).unwrap();
        proptest::prop_assert!(color.srgb().iter().all(|c| (0.0..=1.0).contains(c)));
        proptest::prop_assert!(!color.css().is_empty());
    }
}
