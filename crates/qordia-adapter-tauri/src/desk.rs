//! The desktop around a desk: its tray, its icon, the prompt for desks opened from links,
//! start-up failure reports, and staying in the tray when the last window closes.

use std::sync::Arc;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Runtime};

use qordia_core::Limit;
use qordia_manifest::Manifest;
use qordia_runtime::Runtime as Desk;
use qordia_types::CommandInfo;

use crate::brand::{self, Brand};
use crate::desk;

/// The id of the desk's tray icon.
const TRAY: &str = "desk";
/// How the tray menu's item of a module's command starts its id; the command's id follows.
const COMMAND: &str = "command:";
const DIAGNOSTICS: &str = "diagnostics";
const ABOUT: &str = "about";
const SIGN_OUT: &str = "sign-out";
const QUIT: &str = "quit";

/// Adds the tray icon of the desk `manifest` describes: its name, with "(unmanaged)" when the
/// computer is `unmanaged` by machine policy, its `icon` (or the runtime's own), and a menu of the
/// modules' `commands`, then Collect diagnostics, which has `diagnose` collect them off the event
/// loop, then About, then Sign out if users sign in, then Quit. A click shows the desk's home, and a
/// right-click the menu.
///
/// # Errors
///
/// When the menu or the tray icon cannot be created.
pub fn tray<R: Runtime, M: Manager<R>>(
    manager: &M,
    manifest: &Manifest,
    commands: &[CommandInfo],
    icon: Option<Image<'static>>,
    unmanaged: bool,
    diagnose: impl Fn(&Desk) + Send + Sync + 'static,
) -> tauri::Result<()> {
    let diagnose = Arc::new(diagnose);
    let menu = Menu::new(manager)?;
    let about = manager.try_state::<Brand>().map(|brand| brand.about());
    for item in items(commands, about, manifest.auth().is_some()) {
        match item {
            Some((id, title)) => {
                menu.append(&MenuItem::with_id(manager, id, title, true, None::<&str>)?)?;
            }
            None => menu.append(&PredefinedMenuItem::separator(manager)?)?,
        }
    }
    let name = &manifest.platform().name;
    let tooltip = if unmanaged {
        format!("{name} (unmanaged)")
    } else {
        name.clone()
    };
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip(tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                with_desk(tray.app_handle(), Desk::show_home);
            }
        })
        .on_menu_event(move |app, event| match event.id().as_ref() {
            DIAGNOSTICS => {
                let diagnose = Arc::clone(&diagnose);
                with_desk(app, move |desk| diagnose(desk));
            }
            ABOUT => brand::show_about(app),
            SIGN_OUT => with_desk(app, Desk::sign_out),
            QUIT => with_desk(app, Desk::quit),
            id => {
                if let Some(command) = command_of(id) {
                    let command = command.to_owned();
                    with_desk(app, move |desk| desk.run_for_user(&command));
                }
            }
        });
    let icon = icon.or_else(|| manager.app_handle().default_window_icon().cloned());
    if let Some(icon) = icon {
        tray = tray.icon(icon);
    }
    tray.build(manager)?;
    Ok(())
}

/// Shows the PNG image `png` in the tray of `app`, or the icon of its windows with `None`. Posted
/// to the event loop, which Tauri would otherwise wait for, once decoded.
pub(crate) fn set_tray_icon<R: Runtime>(app: &AppHandle<R>, png: Option<Vec<u8>>) {
    // Here, so the event loop only swaps the icon.
    let theirs = png.and_then(|png| icon(&png));
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        let Some(tray) = handle.tray_by_id(TRAY) else {
            return;
        };
        let shown = theirs.or_else(|| handle.default_window_icon().cloned());
        if let Err(error) = tray.set_icon(shown) {
            tracing::warn!(%error, "cannot change the tray icon");
        }
    });
    if let Err(error) = posted {
        tracing::warn!(%error, "cannot change the tray icon");
    }
}

/// The tray menu's items, in order: each module command's id and title, a line (`None`) after
/// them, then Collect diagnostics, then `about`, the About page's title, then Sign out if users
/// sign in, then Quit. A `&` in a title shows as itself, rather than marking the key that picks
/// the item.
fn items(
    commands: &[CommandInfo],
    about: Option<String>,
    signs_in: bool,
) -> Vec<Option<(String, String)>> {
    let mut items: Vec<_> = commands
        .iter()
        .map(|c| Some((format!("{COMMAND}{}", c.id), c.title.clone())))
        .collect();
    if !items.is_empty() {
        items.push(None);
    }
    items.push(Some((
        DIAGNOSTICS.to_owned(),
        "Collect diagnostics".to_owned(),
    )));
    if let Some(about) = about {
        items.push(Some((ABOUT.to_owned(), about)));
    }
    if signs_in {
        items.push(Some((SIGN_OUT.to_owned(), "Sign out".to_owned())));
    }
    items.push(Some((QUIT.to_owned(), "Quit".to_owned())));
    let shown = |(id, title): (String, String)| (id, title.replace('&', "&&"));
    items.into_iter().map(|item| item.map(shown)).collect()
}

/// The command whose tray menu item is `id`, if it is a command's.
fn command_of(id: &str) -> Option<&str> {
    id.strip_prefix(COMMAND)
}

/// Has the runtime do `this`, off the event loop, which it may be waiting for.
pub fn with_desk<R: Runtime>(app: &AppHandle<R>, this: impl FnOnce(&Desk) + Send + 'static) {
    if let Some(desk) = desk(app) {
        tauri::async_runtime::spawn_blocking(move || this(&desk));
    }
}

/// An icon of the desk from PNG or ICO bytes, or `None` to keep the runtime's own icon. One wider
/// or taller than [`Limit::IconSide`] is refused before it is decoded.
#[must_use]
pub fn icon(bytes: &[u8]) -> Option<Image<'static>> {
    decoded(bytes)
        .inspect_err(|error| tracing::warn!(%error, "cannot decode an icon of the desk"))
        .ok()
}

fn decoded(bytes: &[u8]) -> image::ImageResult<Image<'static>> {
    let side = u32::try_from(Limit::IconSide.max()).unwrap_or(u32::MAX);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(limits);
    let rgba = reader.decode()?.into_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(Image::new_owned(rgba.into_raw(), width, height))
}

/// Asks whether to open a desk that came from a `qordia://` link, which any web page can
/// open. The origin leads, because the desk's name is the manifest's own claim.
#[must_use]
pub fn confirm_link(origin: &str, name: &str) -> bool {
    let description = format!(
        "{origin} wants to open the desk \u{201c}{name}\u{201d}.\n\nOpen it only if you trust this site."
    );
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Open a desk from a link?")
        .set_description(description)
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show();
    answer == rfd::MessageDialogResult::Ok
}

/// Tells the user what happened, in a dialog: `Ok` as news, `Err` as a failure.
pub fn tell(told: &Result<String, String>) {
    match told {
        Ok(message) => dialog(rfd::MessageLevel::Info, message),
        Err(message) => dialog(rfd::MessageLevel::Error, message),
    }
}

/// Reports a failure to start: on stderr, and in a dialog in release builds, which have no
/// console on Windows.
pub fn report_failure(message: &str) {
    eprintln!("qordia: {message}");
    if cfg!(not(debug_assertions)) {
        dialog(rfd::MessageLevel::Error, message);
    }
}

/// Shows `message` in a dialog at `level`, until the user closes it.
fn dialog(level: rfd::MessageLevel, message: &str) {
    rfd::MessageDialog::new()
        .set_level(level)
        .set_title("Qordia")
        .set_description(message)
        .show();
}

/// The run-loop handler: closing the last window keeps the desk in the tray, and only an
/// explicit exit (Quit) ends it.
pub fn keep_running_in_tray<R: Runtime>(_app: &AppHandle<R>, event: RunEvent) {
    if let RunEvent::ExitRequested {
        code: None, api, ..
    } = event
    {
        api.prevent_exit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG image of `width` by `height` transparent pixels.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let image = image::RgbaImage::new(width, height);
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn icons_decode_up_to_the_limit_on_their_side() {
        let side = u32::try_from(Limit::IconSide.max()).unwrap();
        let decoded = icon(&png(side, 2)).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (side, 2));
        assert!(icon(&png(side + 1, 2)).is_none());
        assert!(icon(&png(2, side + 1)).is_none());
        assert!(icon(b"not an image").is_none());
    }

    #[test]
    fn the_tray_lists_the_commands_then_diagnostics_about_sign_out_and_quit() {
        let tools = CommandInfo {
            id: "acme.tools.show".to_owned(),
            title: "R&D tools".to_owned(),
            hotkey: None,
            module: "acme.tools".to_owned(),
            module_title: "Tools".to_owned(),
        };
        let item = |id: &str, title: &str| Some((id.to_owned(), title.to_owned()));
        let listed = [
            item("command:acme.tools.show", "R&&D tools"),
            None,
            item("diagnostics", "Collect diagnostics"),
            item("about", "About R&&D Desk"),
            item("sign-out", "Sign out"),
            item("quit", "Quit"),
        ];
        let about = Some("About R&D Desk".to_owned());
        assert_eq!(items(&[tools], about, true), listed);
        let plain = [listed[2].clone(), item("quit", "Quit")];
        assert_eq!(items(&[], None, false), plain, "no theme to show");
        assert_eq!(
            command_of("command:acme.tools.show"),
            Some("acme.tools.show")
        );
        assert_eq!(command_of(QUIT), None);
    }
}
