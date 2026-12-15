//! The desk's look: its theme in the mode the system and the user choose, which every page hears
//! of when it changes.

use qordia_core::{InstanceId, Srgb8};
use qordia_manifest::Manifest;
use qordia_permissions::Command;
use qordia_runtime::theme_app_icon;
use qordia_theme::fakes::{default_with, stacked};
use qordia_theme::{Backdrop, MemoryTheme, SystemLook, ThemeFiles, ThemeStack, default_theme};
use qordia_types::ErrorCode;
use qordia_windows::{Frame, PageFont, Scheme};
use serde_json::{Value, json};

use crate::choosing::{desk_of, desk_with_modules, signed_in_with, start, started, window};
use crate::layouts::opened;
use crate::settings::toasts;
use crate::support::{
    Answered, Desk, ISSUER, fixture_with, open_asked, sign_in, sign_out, signed_in_on,
};

pub(crate) fn theme(desk: &Desk, from: &InstanceId) -> Value {
    desk.call(from, Command::GetTheme, &json!({})).ok()
}

pub(crate) fn pick(desk: &Desk, from: &InstanceId, mode: &str) -> Answered {
    desk.call(from, Command::SetThemeMode, &json!({ "mode": mode }))
}

/// The modes every page was told of since the last look, with how many pages heard each.
fn told(desk: &Desk) -> Vec<(Value, usize)> {
    let events = desk.events.take().into_iter();
    let told = events.filter(|(event, _)| event["type"] == "theme.changed");
    told.map(|(event, to)| (event["theme"]["mode"].clone(), to.len()))
        .collect()
}

/// The fixture desk with `theme` as its manifest's.
pub(crate) fn manifest_with(theme: &Value) -> Manifest {
    fixture_with(|manifest| manifest["theme"] = theme.clone())
}

#[test]
fn a_desk_shows_the_default_theme_in_the_mode_the_system_asks_for() {
    let (desk, opened) = started(&[]);
    let blotter = window(&opened, "blotter");
    let light = theme(&desk, &blotter);
    assert_eq!(light["mode"], "light");
    assert_eq!(light["choice"], "system");
    assert_eq!(light["reducedMotion"], false);
    assert_eq!(light["theme"]["productName"], "Qordia");
    assert_eq!(light["theme"].get("notificationSound"), None);
    assert_eq!(light["tokens"]["color.surface"], "#ffffff");

    desk.look.set(SystemLook {
        dark: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(told(&desk), [(json!("dark"), opened.len())]);
    desk.runtime.tick();
    assert_eq!(told(&desk), [], "nothing changed");
    desk.look.set(SystemLook {
        high_contrast: true,
        reduced_motion: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(told(&desk), [(json!("high-contrast"), opened.len())]);
    let contrast = theme(&desk, &blotter);
    assert_eq!(contrast["tokens"]["color.surface"], "Canvas");
    assert_eq!(contrast["tokens"]["motion.duration.fast"], "0ms");
    assert_eq!(contrast["reducedMotion"], true);
}

#[test]
fn more_contrast_shows_the_theme_light_or_dark_as_the_user_chose() {
    let (desk, opened) = started(&[]);
    let blotter = window(&opened, "blotter");
    pick(&desk, &blotter, "dark").ok();
    desk.look.set(SystemLook {
        more_contrast: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    let state = theme(&desk, &blotter);
    assert_eq!(state["mode"], "high-contrast");
    assert_eq!(state["tokens"]["color.surface"], "#1b1d21");
}

#[test]
fn a_desk_that_starts_dark_shows_dark_from_its_first_page() {
    let desk = desk_with_modules(manifest_with(&json!({})), &[]);
    desk.look.set(SystemLook {
        dark: true,
        ..SystemLook::default()
    });
    let (desk, opened) = start(desk);
    assert_eq!(theme(&desk, &window(&opened, "blotter"))["mode"], "dark");
    desk.runtime.tick();
    assert_eq!(told(&desk), []);
}

#[test]
fn the_users_mode_beats_the_desks_and_high_contrast_beats_both() {
    let desk = desk_with_modules(manifest_with(&json!({ "mode": "dark" })), &[]);
    let (desk, opened) = start(desk);
    let blotter = window(&opened, "blotter");
    let state = theme(&desk, &blotter);
    assert_eq!(
        (&state["choice"], &state["mode"]),
        (&json!("dark"), &json!("dark"))
    );

    assert!(pick(&desk, &blotter, "light").ok().is_null());
    assert_eq!(told(&desk), [(json!("light"), opened.len())]);
    assert_eq!(theme(&desk, &blotter)["choice"], "light");
    pick(&desk, &blotter, "light").ok();
    assert_eq!(told(&desk), [], "the mode the user has");

    desk.look.set(SystemLook {
        high_contrast: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    let state = theme(&desk, &blotter);
    assert_eq!(
        (&state["choice"], &state["mode"]),
        (&json!("light"), &json!("high-contrast"))
    );
    assert_eq!(
        pick(&desk, &blotter, "dim").error().0,
        ErrorCode::InvalidInput
    );
}

#[test]
fn each_user_has_their_own_mode() {
    let (desk, opened) = signed_in_with(&[]);
    pick(&desk, &window(&opened, "blotter"), "dark").ok();
    assert_eq!(told(&desk).len(), 1);
    // `user` signs in once the last has signed out: the first window the desk opens for them.
    let next = |user: &'static str| {
        sign_out(&desk);
        desk.user.set(user);
        sign_in(&desk);
        open_asked(&desk).swap_remove(0).instance
    };
    assert_eq!(theme(&desk, &next("bob"))["mode"], "light");
    assert_eq!(theme(&desk, &next("alice"))["mode"], "dark");
}

#[test]
fn a_desk_that_starts_signed_in_shows_the_users_mode_and_hears_them_change_it() {
    // A desk that keeps its session for the next start, as one that never locks does.
    let auth = json!({"issuer": ISSUER, "clientId": "desk", "scopes": ["trades"]});
    let manifest = || fixture_with(|manifest| manifest["auth"] = auth.clone());
    let desk = desk_with_modules(manifest(), &[]);
    let opened = signed_in_on(&desk);
    pick(&desk, &opened[0].instance, "dark").ok();

    let next = desk.again_on(manifest());
    let window = open_asked(&next).swap_remove(0).instance;
    assert_eq!(theme(&next, &window)["mode"], "dark");
    next.events.take();
    pick(&next, &window, "system").ok();
    let modes: Vec<Value> = told(&next).into_iter().map(|(mode, _)| mode).collect();
    assert_eq!(modes, ["light"], "back to the system's light");
}

#[test]
fn windows_draw_the_desks_frame_and_themed_pages_get_its_variables() {
    let manifest =
        fixture_with(|manifest| manifest["apps"][1]["theme"] = json!({ "inject": "off" }));
    let desk = desk_with_modules(manifest, &[toasts()]);
    desk.runtime.start();
    let requests = desk.serve();
    let opened = opened(&requests);
    let variables = |app: &str| {
        let spec = opened.iter().find(|spec| spec.app.as_str() == app);
        spec.unwrap().theme.clone().map(|theme| theme.variables)
    };
    assert_eq!(
        variables("blotter").unwrap()["--q-color-surface"],
        "#ffffff"
    );
    assert_eq!(variables("chart"), None, "its pages take none of the theme");
    assert!(variables("acme.toasts").is_some());
    let opaque = opened.iter().all(|spec| !spec.translucent);
    assert!(opaque, "the default theme has no backdrop");
    let title_bar = |desk: &Desk| {
        let frame = desk.host.frame();
        (frame.scheme, frame.colors.map(|colors| colors.background))
    };
    let rgb = |red, green, blue| Some(Srgb8 { red, green, blue });
    assert_eq!(title_bar(&desk), (Scheme::Light, rgb(0xf3, 0xf4, 0xf6)));

    desk.look.set(SystemLook {
        dark: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(title_bar(&desk), (Scheme::Dark, rgb(0x20, 0x23, 0x28)));
    desk.look.set(SystemLook {
        high_contrast: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(desk.host.frame(), Frame::default(), "the system draws it");
}

/// Qordia's default theme with `backdrop` behind module windows.
fn with_backdrop(backdrop: &str) -> ThemeStack {
    let chrome = json!({ "backdrop": backdrop });
    stacked(default_with(|manifest| manifest["chrome"] = chrome)).unwrap()
}

#[test]
fn module_windows_show_the_themes_backdrop_while_the_system_shows_one() {
    let mut desk = desk_of(&[toasts()]);
    desk.runtime = desk.runtime.with_theme(with_backdrop("mica"));
    desk.look.set(SystemLook {
        transparency: true,
        ..SystemLook::default()
    });
    desk.runtime.start();
    let requests = desk.serve();
    let opened = opened(&requests);
    let spec = |app: &str| opened.iter().find(|spec| spec.app.as_str() == app).unwrap();
    assert!(spec("acme.toasts").translucent);
    assert!(!spec("blotter").translucent, "apps paint their own pages");
    let blotter = spec("blotter").instance.clone();
    let shown = |desk: &Desk| {
        let told = theme(desk, &blotter)["backdrop"].clone();
        (desk.host.frame().backdrop, told)
    };
    assert_eq!(shown(&desk), (Backdrop::Mica, json!("mica")));

    desk.look.set(SystemLook::default());
    desk.runtime.tick();
    let none = (Backdrop::None, json!("none"));
    assert_eq!(shown(&desk), none, "the system shows none");
    desk.look.set(SystemLook {
        transparency: true,
        high_contrast: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(shown(&desk), none, "high contrast shows none");
}

#[test]
fn themed_pages_load_the_themes_fonts_under_families_of_their_own() {
    let font = json!({ "family": "Acme Sans", "src": "assets/acme.woff2", "weight": "400 700" });
    let mut files = default_with(|manifest| manifest["assets"] = json!({ "fonts": [font] }));
    files.insert("assets/acme.woff2", b"font".to_vec());
    let stack = stacked(files).unwrap();
    let family = format!("Acme Sans ({})", stack.package().about().id());
    let manifest =
        fixture_with(|manifest| manifest["apps"][1]["theme"] = json!({ "inject": "off" }));
    let mut desk = desk_with_modules(manifest, &[]);
    desk.runtime = desk.runtime.with_theme(stack);
    desk.runtime.start();
    let requests = desk.serve();
    let opened = opened(&requests);
    let theme = |app: &str| {
        let spec = opened.iter().find(|spec| spec.app.as_str() == app);
        spec.unwrap().theme.clone()
    };
    let font = PageFont {
        family,
        file: "assets/acme.woff2".to_owned(),
        weight: "400 700".to_owned(),
        italic: false,
    };
    assert_eq!(theme("blotter").unwrap().fonts, [font]);
    assert_eq!(theme("chart"), None, "no fonts either");
}

/// Qordia's default theme with tray icons for a light and a dark taskbar.
fn with_tray_icons() -> ThemeStack {
    let assets = json!({ "trayIcon": "assets/tray.png", "trayIconDark": "assets/tray-dark.png" });
    let mut files = default_with(|manifest| manifest["assets"] = assets);
    files.insert("assets/tray.png", b"light".to_vec());
    files.insert("assets/tray-dark.png", b"dark".to_vec());
    stacked(files).unwrap()
}

#[test]
fn the_tray_shows_the_themes_icon_for_the_taskbar() {
    let mut desk = desk_of(&[]);
    desk.runtime = desk.runtime.with_theme(with_tray_icons());
    let (desk, opened) = start(desk);
    assert_eq!(desk.host.tray_icons(), [Some(b"light".to_vec())]);
    pick(&desk, &window(&opened, "blotter"), "dark").ok();
    assert_eq!(
        desk.host.tray_icons(),
        [],
        "the mode leaves the tray as it is"
    );
    desk.events.take();

    desk.look.set(SystemLook {
        dark_taskbar: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(desk.host.tray_icons(), [Some(b"dark".to_vec())]);
    assert_eq!(told(&desk), [], "the pages' look is the same");
    desk.runtime.tick();
    assert_eq!(desk.host.tray_icons(), [], "nothing changed");
    desk.look.set(SystemLook {
        high_contrast: true,
        dark_taskbar: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(desk.host.tray_icons(), [None], "the windows' icon");
}

#[test]
fn pages_hear_where_the_themes_logo_for_the_look_and_notification_sound_load_from() {
    let assets = json!({ "logo": "assets/logo.svg", "logoDark": "assets/logo-dark.svg",
        "sounds": { "notification": "assets/chime.wav" } });
    let mut files = default_with(|manifest| manifest["assets"] = assets);
    for file in [
        "assets/logo.svg",
        "assets/logo-dark.svg",
        "assets/chime.wav",
    ] {
        files.insert(file, b"file".to_vec());
    }
    let mut desk = desk_of(&[]);
    desk.runtime = desk.runtime.with_theme(stacked(files).unwrap());
    let (desk, opened) = start(desk);
    let blotter = window(&opened, "blotter");
    let info = theme(&desk, &blotter)["theme"].clone();
    let sound = &info["notificationSound"];
    assert_eq!(sound, "theme:assets/chime.wav", "where the host serves it");
    assert_eq!(info["logo"], "theme:assets/logo.svg");
    desk.look.set(SystemLook {
        dark: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    let logo = &theme(&desk, &blotter)["theme"]["logo"];
    assert_eq!(logo, "theme:assets/logo-dark.svg", "on a dark background");
}

#[test]
fn the_themes_app_icon_is_read_from_its_files() {
    let assets = json!({ "appIcon": "assets/app.png" });
    let mut files = default_with(|manifest| manifest["assets"] = assets);
    files.insert("assets/app.png", b"app".to_vec());
    let stack = stacked(files).unwrap();
    let unfiled = stack.clone().with_files(None);
    assert_eq!(theme_app_icon(&unfiled), None, "no files to read it from");
    let unread = stack
        .clone()
        .with_files(Some(ThemeFiles::new(MemoryTheme::default())));
    assert_eq!(theme_app_icon(&unread), None);
    assert_eq!(theme_app_icon(&stack), Some(b"app".to_vec()));
    let plain = ThemeStack::plain(default_theme().unwrap());
    assert_eq!(theme_app_icon(&plain), None, "the default gives none");
}

#[test]
fn a_tray_icon_that_cannot_be_read_is_read_again_at_the_next_change() {
    let unread = Some(ThemeFiles::new(MemoryTheme::default()));
    let mut desk = desk_of(&[]);
    desk.runtime = desk
        .runtime
        .with_theme(with_tray_icons().with_files(unread));
    let (desk, opened) = start(desk);
    assert_eq!(desk.host.tray_icons(), [None], "the windows' icon");
    pick(&desk, &window(&opened, "blotter"), "dark").ok();
    assert_eq!(desk.host.tray_icons(), [None], "read again");
}

#[test]
fn a_desk_with_an_icon_of_its_own_keeps_it_in_the_tray() {
    let mut desk = desk_of(&[]);
    desk.runtime = desk
        .runtime
        .with_theme(with_tray_icons())
        .with_own_icon(true);
    desk.runtime.start();
    desk.look.set(SystemLook {
        dark_taskbar: true,
        ..SystemLook::default()
    });
    desk.runtime.tick();
    assert_eq!(desk.host.tray_icons(), []);
}
