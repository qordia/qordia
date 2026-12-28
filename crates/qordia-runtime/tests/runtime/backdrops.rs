//! The backdrop that a theme puts behind module windows, while the system shows one.

use qordia_core::InstanceId;
use qordia_permissions::Command;
use qordia_theme::fakes::{default_with, stacked};
use qordia_theme::{Backdrop, SystemLook};
use qordia_windows::WindowSpec;
use serde_json::{Value, json};

use crate::choosing::desk_of;
use crate::layouts::opened;
use crate::settings::toasts;
use crate::support::Desk;
use crate::theming::theme;

/// A desk of `modules` under a theme with Mica, on a system that shows backdrops, and the windows it
/// opened.
fn mica(modules: &[Value]) -> (Desk, Vec<WindowSpec>) {
    let theme = default_with(|manifest| manifest["chrome"] = json!({ "backdrop": "mica" }));
    let mut desk = desk_of(modules);
    desk.runtime = desk.runtime.with_theme(stacked(theme).unwrap());
    shows_backdrops(&desk, true);
    desk.runtime.start();
    let windows = opened(&desk.serve()).into_iter().cloned().collect();
    (desk, windows)
}

fn shows_backdrops(desk: &Desk, transparency: bool) {
    desk.look.set(SystemLook {
        transparency,
        ..SystemLook::default()
    });
}

/// The window of the app or module `id`.
fn of<'a>(windows: &'a [WindowSpec], id: &str) -> &'a WindowSpec {
    windows.iter().find(|spec| spec.app.as_str() == id).unwrap()
}

#[test]
fn module_windows_show_the_themes_backdrop_while_the_system_shows_one() {
    let (desk, windows) = mica(&[toasts()]);
    assert!(of(&windows, "acme.toasts").translucent);
    let blotter = of(&windows, "blotter");
    assert!(!blotter.translucent, "apps paint their own pages");
    let shown = |desk: &Desk| {
        let told = theme(desk, &blotter.instance)["backdrop"].clone();
        (desk.host.frame().backdrop, told)
    };
    assert_eq!(shown(&desk), (Backdrop::Mica, json!("mica")));

    shows_backdrops(&desk, false);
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
fn a_module_window_can_do_without_the_themes_backdrop() {
    let mut dock = toasts();
    dock["id"] = json!("acme.dock");
    dock["contributes"] = json!({});
    dock["window"] = json!({ "backdrop": false });
    let (desk, windows) = mica(&[toasts(), dock]);
    let (toasts, dock) = (of(&windows, "acme.toasts"), of(&windows, "acme.dock"));
    assert!(toasts.translucent && !dock.translucent);
    let told = |page: &InstanceId| {
        let theme = desk.call_module(page, Command::GetTheme, &json!({}));
        theme.ok()["backdrop"].clone()
    };
    let pages = [&toasts.instance, &dock.instance];
    assert_eq!(pages.map(told), [json!("mica"), json!("none")]);

    let heard = |transparency| {
        desk.events.take();
        shows_backdrops(&desk, transparency);
        desk.runtime.tick();
        let events = desk.events.take();
        pages.map(|page| {
            let mut heard = events.iter().filter(|(_, to)| to.contains(page));
            let (event, _) = heard.next().unwrap();
            assert!(heard.next().is_none(), "each page hears it once");
            event["theme"]["backdrop"].clone()
        })
    };
    assert_eq!(heard(false), [json!("none"), json!("none")]);
    assert_eq!(heard(true), [json!("mica"), json!("none")]);
}
