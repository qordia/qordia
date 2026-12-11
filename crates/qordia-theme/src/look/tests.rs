use super::*;

#[test]
fn high_contrast_wins_else_the_choice_else_the_system() {
    let look = |dark, high_contrast| SystemLook {
        dark,
        high_contrast,
        ..SystemLook::default()
    };
    for choice in ModeChoice::ALL {
        assert_eq!(mode(choice, &look(false, true)), Mode::HighContrast);
    }
    assert_eq!(mode(ModeChoice::System, &look(true, false)), Mode::Dark);
    assert_eq!(mode(ModeChoice::System, &look(false, false)), Mode::Light);
    assert_eq!(mode(ModeChoice::Light, &look(true, false)), Mode::Light);
    assert_eq!(mode(ModeChoice::Dark, &look(false, false)), Mode::Dark);
}

#[test]
fn names_read_back() {
    for choice in ModeChoice::ALL {
        assert_eq!(ModeChoice::parse(choice.name()), Some(choice));
    }
    assert_eq!(ModeChoice::parse("high-contrast"), None);
    let names = Mode::ALL.map(Mode::name);
    assert_eq!(names, ["light", "dark", "high-contrast"]);
}
