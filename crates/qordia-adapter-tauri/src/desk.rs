//! The desktop around a desk: its tray, its icon, the prompt for desks opened from links,
//! start-up failure reports, and staying in the tray when the last window closes.

#[cfg(windows)]
use core::time::Duration;
use std::sync::Arc;
#[cfg(windows)]
use std::sync::mpsc::SyncSender;
#[cfg(windows)]
use std::thread;

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Runtime, WebviewWindow};

use qordia_core::Limit;
use qordia_runtime::Runtime as Desk;
use qordia_windows::{DeskText, Question};

use crate::brand;
use crate::desk;

/// The id of the desk's tray icon.
const TRAY: &str = "desk";
/// How the tray menu's item of a module's command starts its id; the command's id follows.
const COMMAND: &str = "command:";
const DIAGNOSTICS: &str = "diagnostics";
const ABOUT: &str = "about";
const SIGN_OUT: &str = "sign-out";
const QUIT: &str = "quit";

/// Adds the desk's tray icon: its `icon` (or the runtime's own), and the tooltip and menu the
/// runtime's text gives it. Its item Collect diagnostics has `diagnose` collect them off the event
/// loop. A click shows the desk's home, and a right-click the menu.
///
/// # Errors
///
/// When the tray icon cannot be created.
pub fn tray<R: Runtime, M: Manager<R>>(
    manager: &M,
    icon: Option<Image<'static>>,
    diagnose: impl Fn(&Desk) + Send + Sync + 'static,
) -> tauri::Result<()> {
    let diagnose = Arc::new(diagnose);
    let mut tray = TrayIconBuilder::with_id(TRAY)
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

/// Shows `text` in the tray of `app` and on its About page. The tray's menu is made on the event
/// loop.
pub(crate) fn set_text<R: Runtime>(app: &AppHandle<R>, text: DeskText) {
    brand::set_text(app, &text);
    let (items, tooltip) = (items(&text), text.tooltip);
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        let Some(tray) = handle.tray_by_id(TRAY) else {
            return;
        };
        let menu = menu(&handle, items);
        let set = menu.and_then(|menu| tray.set_menu(Some(menu)));
        if let Err(error) = set.and_then(|()| tray.set_tooltip(Some(tooltip))) {
            tracing::warn!(%error, "cannot change the tray's text");
        }
    });
    if let Err(error) = posted {
        tracing::warn!(%error, "cannot change the tray's text");
    }
}

/// The tray's menu of `items`.
fn menu<R: Runtime>(app: &AppHandle<R>, items: Vec<Item>) -> tauri::Result<Menu<R>> {
    let menu = Menu::new(app)?;
    for item in items {
        match item {
            Some((id, title)) => {
                menu.append(&MenuItem::with_id(app, id, title, true, None::<&str>)?)?;
            }
            None => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    Ok(menu)
}

/// An item of the tray's menu, its id and title, or a line (`None`).
type Item = Option<(String, String)>;

/// The tray menu's items in `text`, in order: each module command's, a line after them, then
/// Collect diagnostics, then About if the desk has its page, then Sign out if users sign in, then
/// Quit. A `&` in a title shows as itself, rather than marking the key that picks the item.
fn items(text: &DeskText) -> Vec<Item> {
    let commands = text.commands.iter();
    let mut items: Vec<_> = commands
        .map(|c| Some((format!("{COMMAND}{}", c.id), c.title.clone())))
        .collect();
    if !items.is_empty() {
        items.push(None);
    }
    let after = [
        Some((DIAGNOSTICS, text.collect_diagnostics.clone())),
        text.about.clone().map(|about| (ABOUT, about)),
        text.sign_out.clone().map(|sign_out| (SIGN_OUT, sign_out)),
        Some((QUIT, text.quit.clone())),
    ];
    items.extend(
        after
            .into_iter()
            .flatten()
            .map(|(id, title)| Some((id.to_owned(), title))),
    );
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

/// Asks the user `question` in a dialog over `window`, and waits for the answer. The answer that
/// changes nothing comes first, so it is what Enter gives, and what closing the dialog gives too.
pub(crate) fn answers<R: Runtime>(window: &WebviewWindow<R>, question: Question) -> bool {
    let Question {
        title,
        text,
        yes,
        no,
    } = question;
    let answer = rfd::MessageDialog::new()
        .set_parent(window)
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(no, yes.clone()))
        .show();
    answer == rfd::MessageDialogResult::Custom(yes)
}

/// Tells the user what happened, in a dialog: `Ok` as news, `Err` as a failure.
pub fn tell(told: &Result<String, String>) {
    match told {
        Ok(message) => dialog(rfd::MessageLevel::Info, message),
        Err(message) => dialog(rfd::MessageLevel::Error, message),
    }
}

/// Reports a failure to start: on stderr, and, unless the desk runs `headless` for a script, in a
/// dialog in release builds, which have no console on Windows.
pub fn report_failure(message: &str, headless: bool) {
    eprintln!("qordia: {message}");
    if cfg!(not(debug_assertions)) && !headless {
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

/// Whether `event` ends the desk: an explicit exit, unlike the last window closing.
#[must_use]
pub fn desk_ends(event: &RunEvent) -> bool {
    matches!(
        event,
        RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit
    )
}

/// Runs `beat` on a thread of its own, again and again, `every` after the last, but only once the
/// event loop of `app` has answered. Until `beat` returns `false`, or the event loop ends.
#[cfg(windows)]
pub fn while_responsive<R: Runtime>(
    app: &AppHandle<R>,
    every: Duration,
    mut beat: impl FnMut() -> bool + Send + 'static,
) {
    let app = app.clone();
    let beating = move || {
        loop {
            if !runs(&app) || !beat() {
                return;
            }
            thread::sleep(every);
        }
    };
    let thread = thread::Builder::new().name("qordia-beat".to_owned());
    if let Err(error) = thread.spawn(beating) {
        tracing::warn!(%error, "nothing tells that the event loop runs");
    }
}

/// Whether the event loop of `app` runs: it waits until the loop answers.
#[cfg(windows)]
fn runs<R: Runtime>(app: &AppHandle<R>) -> bool {
    let ask = |answer: SyncSender<()>| {
        app.run_on_main_thread(move || {
            answer.try_send(()).ok();
        })
    };
    crate::environment::answered(ask).is_ok()
}

#[cfg(test)]
mod tests {
    use qordia_types::CommandInfo;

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
            title: "Outils R&D".to_owned(),
            hotkey: None,
            module: "acme.tools".to_owned(),
            module_title: "Outils".to_owned(),
        };
        let text = |words: [&str; 4]| DeskText {
            commands: vec![tools.clone()],
            collect_diagnostics: words[0].to_owned(),
            about: Some(words[1].to_owned()),
            sign_out: Some(words[2].to_owned()),
            quit: words[3].to_owned(),
            ..DeskText::default()
        };
        let item = |id: &str, title: &str| Some((id.to_owned(), title.to_owned()));
        let listed = [
            item("command:acme.tools.show", "Outils R&&D"),
            None,
            item("diagnostics", "Diagnostics"),
            item("about", "À propos de R&&D"),
            item("sign-out", "Se déconnecter"),
            item("quit", "Quitter"),
        ];
        let french = text([
            "Diagnostics",
            "À propos de R&D",
            "Se déconnecter",
            "Quitter",
        ]);
        assert_eq!(items(&french), listed);
        let plain = DeskText {
            commands: Vec::new(),
            about: None,
            sign_out: None,
            ..french
        };
        let plain_items = [listed[2].clone(), item("quit", "Quitter")];
        assert_eq!(items(&plain), plain_items, "no theme to show");
        assert_eq!(
            command_of("command:acme.tools.show"),
            Some("acme.tools.show")
        );
        assert_eq!(command_of(QUIT), None);
    }
}
