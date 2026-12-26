//! The desk's tray icon and its menu, which lists what the desk's agents did and stops them.

use std::sync::{Arc, Mutex};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use qordia_core::{AppId, Timestamp, lock};
use qordia_runtime::Runtime as Desk;
use qordia_windows::{AgentAction, AgentsText, DeskText};

use crate::brand;
use crate::desk::{icon, with_desk};
use crate::locale::clock_time;

/// The id of the desk's tray icon.
const TRAY: &str = "desk";
/// How the tray menu's item of a module's command starts its id; the command's id follows.
const COMMAND: &str = "command:";
/// How the item that stops an agent starts its id; the agent's app id follows.
const STOP: &str = "stop-agent:";
const DIAGNOSTICS: &str = "diagnostics";
const ABOUT: &str = "about";
const SIGN_OUT: &str = "sign-out";
const QUIT: &str = "quit";

/// What the tray's menu says, and the lines of what each agent did, which change while the menu is
/// open. Held only on the event loop.
struct Shown<R: Runtime> {
    text: DeskText,
    did: Vec<MenuItem<R>>,
}

/// What the tray shows, once the runtime gives the desk's text.
struct TrayMenu<R: Runtime>(Mutex<Option<Shown<R>>>);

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
    manager.manage(TrayMenu::<R>(Mutex::default()));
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
                if let Some(command) = id.strip_prefix(COMMAND) {
                    let command = command.to_owned();
                    with_desk(app, move |desk| desk.run_for_user(&command));
                } else if let Some(Ok(agent)) = id.strip_prefix(STOP).map(AppId::parse) {
                    with_desk(app, move |desk| desk.stop_agent(&agent));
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
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        if let Err(error) = show(&handle, text) {
            tracing::warn!(%error, "cannot change the tray's text");
        }
    });
    if let Err(error) = posted {
        tracing::warn!(%error, "cannot change the tray's text");
    }
}

/// Has the tray of `app` say `text`: in the menu that it has when only what agents did has changed,
/// as the user may have it open, and otherwise in a new one.
fn show<R: Runtime>(app: &AppHandle<R>, text: DeskText) -> tauri::Result<()> {
    let (Some(tray), Some(shown)) = (app.tray_by_id(TRAY), app.try_state::<TrayMenu<R>>()) else {
        brand::set_text(app, &text);
        return Ok(());
    };
    let mut shown = lock(&shown.0);
    if let Some(shown) = &mut *shown
        && without_actions(&shown.text) == without_actions(&text)
    {
        for (line, did) in shown.did.iter().zip(actions(text.agents.as_ref())) {
            line.set_text(line_of(did))?;
        }
        shown.text = text;
        return Ok(());
    }
    brand::set_text(app, &text);
    let (menu, did) = menu(app, &text)?;
    tray.set_menu(Some(menu))?;
    tray.set_tooltip(Some(&text.tooltip))?;
    *shown = Some(Shown { text, did });
    Ok(())
}

/// `text`, with as many actions of agents, but not what they are.
fn without_actions(text: &DeskText) -> DeskText {
    let mut text = text.clone();
    let agents = text.agents.iter_mut().flat_map(|agents| &mut agents.agents);
    for did in agents.flat_map(|agent| &mut agent.did) {
        *did = AgentAction {
            at: Timestamp::EPOCH,
            text: String::new(),
        };
    }
    text
}

/// What the `agents` did, in the order the menu lists it.
fn actions(agents: Option<&AgentsText>) -> impl Iterator<Item = &AgentAction> {
    let agents = agents.into_iter().flat_map(|agents| &agents.agents);
    agents.flat_map(|agent| &agent.did)
}

/// The line of the menu that says what an agent `did`, and when.
fn line_of(did: &AgentAction) -> String {
    let text = shown(&did.text);
    clock_time(did.at).map_or_else(|| text.clone(), |time| format!("{time}  {text}"))
}

/// The tray's menu that says `text`, and its lines of what agents did.
fn menu<R: Runtime>(
    app: &AppHandle<R>,
    text: &DeskText,
) -> tauri::Result<(Menu<R>, Vec<MenuItem<R>>)> {
    let (menu, mut did) = (Menu::new(app)?, Vec::new());
    for item in items(text) {
        match item {
            Item::Entry(id, title) => menu.append(&entry(app, id, &title)?)?,
            Item::Line => menu.append(&PredefinedMenuItem::separator(app)?)?,
            Item::Agents(agents) => menu.append(&agents_menu(app, agents, &mut did)?)?,
        }
    }
    Ok((menu, did))
}

/// The submenu of `agents`, which adds its lines of what they did to `did`.
fn agents_menu<R: Runtime>(
    app: &AppHandle<R>,
    agents: &AgentsText,
    did: &mut Vec<MenuItem<R>>,
) -> tauri::Result<Submenu<R>> {
    let menu = Submenu::new(app, shown(&agents.title), true)?;
    for agent in &agents.agents {
        let of_it = Submenu::new(app, shown(&agent.title), true)?;
        for action in &agent.did {
            let line = MenuItem::new(app, line_of(action), false, None::<&str>)?;
            of_it.append(&line)?;
            did.push(line);
        }
        if let Some(stop) = &agent.stop {
            of_it.append(&entry(app, format!("{STOP}{}", agent.app), stop)?)?;
        }
        menu.append(&of_it)?;
    }
    Ok(menu)
}

/// The item `id` of a menu, which says `title`.
fn entry<R: Runtime>(app: &AppHandle<R>, id: String, title: &str) -> tauri::Result<MenuItem<R>> {
    MenuItem::with_id(app, id, shown(title), true, None::<&str>)
}

/// `title` as a menu shows it: a `&` in it shows as itself, rather than marking the key that picks
/// the item.
pub(crate) fn shown(title: &str) -> String {
    title.replace('&', "&&")
}

/// An item of the tray's menu.
#[derive(Debug, PartialEq, Eq)]
enum Item<'a> {
    /// One that does something: its id and title.
    Entry(String, String),
    /// The submenu of the desk's agents.
    Agents(&'a AgentsText),
    Line,
}

/// The tray menu's items in `text`, in order: each module command's, then the agents', a line after
/// them, then Collect diagnostics, then About if the desk has its page, then Sign out if users sign
/// in, then Quit.
fn items(text: &DeskText) -> Vec<Item<'_>> {
    let commands = text.commands.iter();
    let mut items: Vec<_> = commands
        .map(|c| Item::Entry(format!("{COMMAND}{}", c.id), c.title.clone()))
        .collect();
    items.extend(text.agents.as_ref().map(Item::Agents));
    if !items.is_empty() {
        items.push(Item::Line);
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
            .map(|(id, title)| Item::Entry(id.to_owned(), title)),
    );
    items
}

#[cfg(test)]
mod tests {
    use qordia_types::CommandInfo;
    use qordia_windows::AgentText;

    use super::*;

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
        let item = |id: &str, title: &str| Item::Entry(id.to_owned(), title.to_owned());
        let listed = [
            item("command:acme.tools.show", "Outils R&D"),
            Item::Line,
            item("diagnostics", "Diagnostics"),
            item("about", "À propos de R&D"),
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
        let plain_items = [item("diagnostics", "Diagnostics"), item("quit", "Quitter")];
        assert_eq!(items(&plain), plain_items, "no theme to show");
        assert_eq!(super::shown("Outils R&D"), "Outils R&&D");
    }

    #[test]
    fn only_what_agents_did_changes_an_open_menu() {
        let agents = |did: &[&str], stop: bool| AgentsText {
            title: "Agents".to_owned(),
            agents: vec![AgentText {
                app: AppId::parse("assistant").unwrap(),
                title: "Assistant".to_owned(),
                did: did
                    .iter()
                    .map(|text| AgentAction {
                        at: Timestamp::EPOCH,
                        text: (*text).to_owned(),
                    })
                    .collect(),
                stop: stop.then(|| "Stop Assistant".to_owned()),
            }],
        };
        let text = |agents| DeskText {
            agents: Some(agents),
            ..DeskText::default()
        };
        let before = text(agents(&["find_apps: allowed"], true));
        let items = items(&before);
        assert!(
            matches!(items[..], [Item::Agents(_), Item::Line, ..]),
            "{items:?}"
        );
        for (after, same) in [
            (agents(&["open_app: refused"], true), true),
            (
                agents(&["open_app: refused", "find_apps: allowed"], true),
                false,
            ),
            (agents(&["find_apps: allowed"], false), false),
        ] {
            let after = text(after);
            let stays = without_actions(&before) == without_actions(&after);
            assert_eq!(stays, same, "{after:?}");
        }
    }
}
