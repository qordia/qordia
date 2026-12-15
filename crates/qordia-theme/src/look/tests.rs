use super::*;

#[test]
fn high_contrast_wins_else_the_choice_else_the_system() {
    let look = |dark, high_contrast| SystemLook {
        dark,
        high_contrast,
        ..SystemLook::default()
    };
    for choice in [ModeChoice::System, ModeChoice::Light, ModeChoice::Dark] {
        assert_eq!(mode(choice, &look(false, true)), Mode::HighContrast);
    }
    assert_eq!(mode(ModeChoice::System, &look(true, false)), Mode::Dark);
    assert_eq!(mode(ModeChoice::System, &look(false, false)), Mode::Light);
    assert_eq!(mode(ModeChoice::Light, &look(true, false)), Mode::Light);
    assert_eq!(mode(ModeChoice::Dark, &look(false, false)), Mode::Dark);
    let more = SystemLook {
        more_contrast: true,
        transparency: true,
        ..SystemLook::default()
    };
    assert_eq!(mode(ModeChoice::Dark, &more), Mode::HighContrast);
    assert_eq!(backdrop(Backdrop::Mica, &more), Backdrop::None);
}

#[test]
fn more_contrast_is_light_or_dark_as_the_user_chose() {
    let light = |more_contrast, high_contrast| SystemLook {
        high_contrast,
        more_contrast,
        ..SystemLook::default()
    };
    assert!(light(true, false).chosen(ModeChoice::Dark).dark);
    assert!(!light(true, false).chosen(ModeChoice::System).dark);
    assert!(!light(false, false).chosen(ModeChoice::Dark).dark);
    assert!(!light(true, true).chosen(ModeChoice::Dark).dark);
    let dark = SystemLook {
        dark: true,
        more_contrast: true,
        ..SystemLook::default()
    };
    assert!(!dark.chosen(ModeChoice::Light).dark);
}

#[test]
fn the_themes_backdrop_shows_while_the_system_shows_one_outside_high_contrast() {
    let look = |transparency, high_contrast| SystemLook {
        high_contrast,
        transparency,
        ..SystemLook::default()
    };
    assert_eq!(backdrop(Backdrop::Mica, &look(true, false)), Backdrop::Mica);
    assert_eq!(
        backdrop(Backdrop::Acrylic, &look(true, false)),
        Backdrop::Acrylic
    );
    assert_eq!(
        backdrop(Backdrop::Mica, &look(false, false)),
        Backdrop::None
    );
    assert_eq!(backdrop(Backdrop::Mica, &look(true, true)), Backdrop::None);
    assert_eq!(backdrop(Backdrop::None, &look(true, false)), Backdrop::None);
}

#[test]
fn modes_are_named_as_resolvers_name_them() {
    let names = Mode::ALL.map(Mode::name);
    assert_eq!(names, ["light", "dark", "high-contrast"]);
}
