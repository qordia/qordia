//! What the desk adds to the system menu of an app's window, which opens from the icon in the title bar, by
//! a right click there and with Alt+Space: the user channels, and the windows it can snap to or share a
//! frame with. On Windows only: elsewhere windows have no such menu.

use core::cell::RefCell;
use std::error::Error;
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_sys_windows::{SystemMenu, on_system_menu};
use qordia_windows::{ChannelMenu, MenuPick, SnapMenu, TabAsk};
use tauri::{AppHandle, Manager, Runtime, Window};
use winsafe::{BmpPtrStr, HMENU, IdMenu, IdPos, SysResult, co};

use crate::frame::DeskFrame;
use crate::menus::{Picks, add_menu, only_if};
use crate::reports::{News, Reports};
use crate::seen::shows_apps;
use crate::showing::made_handle;
use crate::snapping;
use crate::tabs::{self, shown_in};
use crate::tray::shown;

/// The id of the line above our items, which comes before theirs.
const LINE: u16 = 0x0010;

/// Has the system menu of `window`, if it shows the pages of apps, say what the look of the window has.
pub(crate) fn window_ready<R: Runtime>(window: &Window<R>) {
    let label = window.label();
    if shows_apps(label)
        && let Err(error) = listen(window)
    {
        tracing::warn!(label, %error, "a window's system menu has only the system's items");
    }
}

/// Fills the menu each time it opens, as other windows come and go meanwhile, and reports what the user
/// picks. It runs while the event loop hands out a message, so it leaves the rest to the thread that
/// reports.
fn listen<R: Runtime>(window: &Window<R>) -> Result<(), Box<dyn Error>> {
    let hwnd = made_handle(window);
    let menu = hwnd.as_ref().and_then(|hwnd| hwnd.GetSystemMenu(false));
    // None has gone without its window, which then needs no menu.
    let (Some(hwnd), Some(menu)) = (hwnd, menu) else {
        return Ok(());
    };
    let (app, label) = (window.app_handle().clone(), window.label().to_owned());
    let items = RefCell::new(Items::default());
    let heard = move |what| match what {
        SystemMenu::Opens => {
            // Out of it meanwhile, as the system may call back.
            let mut ours = items.take();
            if let Err(error) = ours.fill(&app, &label, &menu) {
                tracing::warn!(label, %error, "a window's system menu is not whole");
            }
            items.replace(ours);
        }
        SystemMenu::Picked(id) => {
            let news = items.borrow().picks.of(id).cloned();
            if let (Some(news), Some(instance)) = (news, shown_in(&app, &label)) {
                app.state::<Arc<Reports>>().add(instance, news);
            }
        }
    };
    Ok(on_system_menu(hwnd.ptr().addr(), heard)?)
}

/// Our items in a system menu.
#[derive(Default)]
struct Items {
    picks: Picks<News>,
    /// How many the system menu itself has, with the line above them. The rest are in menus of those.
    count: u32,
}

impl Items {
    /// Has `menu`, that of the window labelled `label`, end with our items as they are now, and no others
    /// of ours.
    fn fill<R: Runtime>(&mut self, app: &AppHandle<R>, label: &str, menu: &HMENU) -> SysResult<()> {
        self.remove(menu)?;
        let Some(instance) = shown_in(app, label) else {
            return Ok(());
        };
        let channels = app.state::<DeskFrame>().look(label);
        let channels = channels.and_then(|look| look.menu);
        let (snap, share) = (snapping::menu(app), tabs::share_menu(app, label));
        if channels.is_none() && snap.is_none() && share.is_none() {
            return Ok(());
        }
        let before = menu.GetMenuItemCount()?;
        let mut added = menu.AppendMenu(co::MF::SEPARATOR, IdMenu::Id(LINE), BmpPtrStr::None);
        if let Some(channels) = &channels {
            added = added.and_then(|()| self.add_channels(menu, channels));
        }
        if let Some(snap) = &snap {
            let others = snapping::others_by_title(app, &instance);
            let is_in_group = snapping::is_in_group(app, &instance);
            added = added.and_then(|()| self.add_snapping(menu, snap, others, is_in_group));
        }
        if let Some(title) = &share {
            let others = snapping::others_to_share(app, &instance);
            let onto = |to| News::TabAsked(TabAsk::Onto(to));
            added = added.and_then(|()| self.picks.add_windows(menu, title, others, onto));
        }
        self.count = menu.GetMenuItemCount()?.saturating_sub(before);
        added
    }

    /// Takes ours out of `menu`, where other programs may have put some of theirs.
    fn remove(&mut self, menu: &HMENU) -> SysResult<()> {
        let id = |at: u32| menu.GetMenuItemID(i32::try_from(at).ok()?);
        let line = (0..menu.GetMenuItemCount()?).find(|at| id(*at) == Some(LINE));
        if let Some(line) = line {
            (0..self.count).try_for_each(|_| menu.DeleteMenu(IdPos::Pos(line)))?;
        }
        *self = Self::default();
        Ok(())
    }

    fn add_channels(&mut self, menu: &HMENU, channels: &ChannelMenu) -> SysResult<()> {
        let within = HMENU::CreatePopupMenu()?;
        for (at, (channel, name)) in (0..).zip(&channels.channels) {
            let what = News::Picked(MenuPick::Channel(channel.clone()));
            self.picks
                .add(&within, co::MF::ENABLED, &shown(name), what)?;
            if *channel == channels.current {
                within.CheckMenuRadioItem(IdPos::Pos(at), IdPos::Pos(at), IdPos::Pos(at))?;
            }
        }
        add_menu(menu, co::MF::ENABLED, &channels.title, &within)
    }

    /// Adds what snaps a window to one of `others`, each with its title, and takes it out of its group if
    /// it `is_in_group`.
    fn add_snapping(
        &mut self,
        menu: &HMENU,
        snap: &SnapMenu,
        others: Vec<(InstanceId, String)>,
        is_in_group: bool,
    ) -> SysResult<()> {
        let (within, has_others) = (HMENU::CreatePopupMenu()?, !others.is_empty());
        for (to, title) in others {
            let sides = HMENU::CreatePopupMenu()?;
            for (side, says) in &snap.sides {
                let (to, side) = (to.clone(), *side);
                let what = News::Picked(MenuPick::SnapTo { to, side });
                self.picks.add(&sides, co::MF::ENABLED, says, what)?;
            }
            add_menu(&within, co::MF::ENABLED, &shown(&title), &sides)?;
        }
        add_menu(menu, only_if(has_others), &snap.title, &within)?;
        let leaves = News::Picked(MenuPick::LeaveGroup);
        self.picks
            .add(menu, only_if(is_in_group), &snap.leave, leaves)
    }
}
