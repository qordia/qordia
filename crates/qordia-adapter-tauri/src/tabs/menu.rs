//! The menu of a tab. It is one of the system's, as the page of the app covers all that is below the strip.

use qordia_core::InstanceId;
use qordia_types::strip_v1::StripMenu;
use qordia_windows::{TabAsk, TabText, Tabs};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};
use winsafe::{HMENU, POINT, SysResult, co};

use super::strip::asks;
use super::{close, known};
use crate::menus::{Picks, only_if};
use crate::showing::{handle, refused};
use crate::snapping;
use crate::strip_page::is_strip;

/// What the user picks in the menu of a tab.
#[derive(Clone)]
enum Pick {
    Ask(TabAsk),
    Close,
}

/// Opens the menu that the user asked for in the strip of `frame`, and does what they pick. The rest of the
/// desk goes on meanwhile.
pub(super) fn open<R: Runtime>(frame: &WebviewWindow<R>) {
    let app = frame.app_handle();
    let asked = {
        let mut known = known(app);
        let asked = known.menu.take();
        asked.and_then(|(instance, at)| {
            let tabs = known.tabs_in(frame.label())?.clone();
            Some((instance, at, tabs, known.how.clone()?.text))
        })
    };
    let Some((instance, at, tabs, text)) = asked else {
        return;
    };
    match pick(frame, &instance, &at, &tabs, &text) {
        Ok(None) => {}
        Ok(Some(Pick::Ask(ask))) => asks(app, instance, ask),
        Ok(Some(Pick::Close)) => {
            let desk = app.clone();
            // From another thread, as `loaded` settles the frames.
            tauri::async_runtime::spawn(async move { close(&desk, &[instance]) });
        }
        Err(error) => tracing::warn!(%instance, %error, "a tab has no menu"),
    }
}

/// Shows the menu of the tab of `instance`, one of `tabs`, and waits for what the user picks.
fn pick<R: Runtime>(
    frame: &WebviewWindow<R>,
    instance: &InstanceId,
    at: &StripMenu,
    tabs: &Tabs,
    text: &TabText,
) -> tauri::Result<Option<Pick>> {
    let Some(hwnd) = handle(frame)? else {
        return Ok(None);
    };
    let mut menu = HMENU::CreatePopupMenu().map_err(refused)?;
    let others = snapping::others_to_share(frame.app_handle(), instance);
    let picks = items(
        &menu,
        places(instance, at.right_to_left, tabs),
        others,
        text,
    );
    let picks = picks.map_err(refused)?;
    let scale = frame.scale_factor()?;
    let place = tauri::LogicalPosition::new(at.x, at.y).to_physical::<i32>(scale);
    let place = hwnd.ClientToScreen(POINT::with(place.x, place.y));
    let picked = place.and_then(|place| {
        let answers = co::TPM::RETURNCMD | co::TPM::NONOTIFY | co::TPM::RIGHTBUTTON;
        menu.TrackPopupMenu(answers, place, &hwnd)
    });
    let picked = picked.map_err(refused);
    // A menu of no window stays until it is destroyed.
    let _destroyed = menu.DestroyMenu();
    let id = picked?.and_then(|id| u16::try_from(id).ok());
    Ok(id.and_then(|id| picks.of(id)).cloned())
}

/// Where the tab of `instance` goes among `tabs` by one place to the left, and to the right.
fn places(instance: &InstanceId, right_to_left: bool, tabs: &Tabs) -> [Option<usize>; 2] {
    let windows = tabs.windows();
    let at = windows.iter().position(|tab| tab == instance);
    let before = at.and_then(|at| at.checked_sub(1));
    let after = at.map(|at| at + 1).filter(|at| *at < windows.len());
    if right_to_left {
        [after, before]
    } else {
        [before, after]
    }
}

fn items(
    menu: &HMENU,
    [left, right]: [Option<usize>; 2],
    others: Vec<(InstanceId, String)>,
    text: &TabText,
) -> SysResult<Picks<Pick>> {
    let mut picks = Picks::default();
    let place = |to: Option<usize>| Pick::Ask(TabAsk::Place(to.unwrap_or_default()));
    picks.add(menu, co::MF::ENABLED, &text.out, Pick::Ask(TabAsk::Out))?;
    picks.add(menu, only_if(left.is_some()), &text.left, place(left))?;
    picks.add(menu, only_if(right.is_some()), &text.right, place(right))?;
    picks.add_windows(menu, &text.onto, others, |to| Pick::Ask(TabAsk::Onto(to)))?;
    picks.add(menu, co::MF::ENABLED, &text.shut, Pick::Close)?;
    Ok(picks)
}

/// The title of the menu that makes the window labelled `label` a tab of another, in its system menu, while
/// windows can share a frame. None for one that others share, as each of its tabs has a menu.
pub(crate) fn share_menu<R: Runtime>(app: &AppHandle<R>, label: &str) -> Option<String> {
    let known = known(app);
    let how = known.how.as_ref()?;
    (!is_strip(label)).then(|| how.text.with.clone())
}

#[cfg(test)]
mod tests {
    use super::super::plan::tests::{ids, sharing};
    use super::*;

    #[test]
    fn a_tab_goes_one_place_along_as_the_strip_runs_and_not_past_its_ends() {
        let [first, second, third] = &ids();
        let arrangement = sharing(&[&[first, second, third]]);
        let tabs = arrangement.tabs(first).unwrap();
        assert_eq!(places(first, false, tabs), [None, Some(1)]);
        assert_eq!(places(second, false, tabs), [Some(0), Some(2)]);
        assert_eq!(places(third, false, tabs), [Some(1), None]);
        assert_eq!(places(first, true, tabs), [Some(1), None]);
    }
}
