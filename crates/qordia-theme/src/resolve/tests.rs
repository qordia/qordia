use super::*;

/// The system colours of CSS Color 4.
const SYSTEM_COLORS: [&str; 19] = [
    "AccentColor",
    "AccentColorText",
    "ActiveText",
    "ButtonBorder",
    "ButtonFace",
    "ButtonText",
    "Canvas",
    "CanvasText",
    "Field",
    "FieldText",
    "GrayText",
    "Highlight",
    "HighlightText",
    "LinkText",
    "Mark",
    "MarkText",
    "SelectedItem",
    "SelectedItemText",
    "VisitedText",
];

#[test]
fn the_contract_names_types_of_the_format_and_system_colours_of_css() {
    for token in TOKENS {
        assert!(TokenType::parse(token.kind).is_some(), "{}", token.path);
        if let Some(forced) = token.forced {
            assert!(SYSTEM_COLORS.contains(&forced), "{}: {forced}", token.path);
        }
    }
}
