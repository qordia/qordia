//! What the desk adds to the system menu of an app's window, which opens from the icon in the title bar, by
//! a right click there and with Alt+Space: the user channels, and the windows it can snap to. On Windows
//! only: elsewhere windows have no such menu.

use core::cell::RefCell;
use std::error::Error;
use std::sync::Arc;

use qordia_core::InstanceId;
use qordia_sys_windows::{SystemMenu, on_system_menu};
use qordia_windows::{ChannelMenu, Kind, MenuPick, SnapMenu};
use tauri::{AppHandle, Manager, Runtime, Window};
use winsafe::{BmpPtrStr, HMENU, IdMenu, IdPos, SysResult, co};

use crate::frame::DeskFrame;
use crate::reports::{News, Reports};
use crate::showing::system_handle;
use crate::tray::shown;
use crate::{page_of, snapping};

/// The id of the line above our items.
const LINE: u16 = 0x0010;

/// The ids of our items: multiples of 16 after that of the line, below those of the system's own.
fn ids() -> impl Iterator<Item = u16> {
    (0x0020..0xF000).step_by(16)
}

/// Has the system menu of `window`, if it is an app's, say what the look of the window has.
pub(crate) fn window_ready<R: Runtime>(window: &Window<R>) {
    if let Some((Kind::App, instance)) = page_of(window.label())
        && let Err(error) = listen(window, &instance)
    {
        tracing::warn!(%instance, %error, "a window's system menu has only the system's items");
    }
}

/// Fills the menu each time it opens, as other windows come and go meanwhile, and reports what the user
/// picks. It runs while the event loop hands out a message, so it leaves the rest to the thread that
/// reports.
fn listen<R: Runtime>(window: &Window<R>, instance: &InstanceId) -> Result<(), Box<dyn Error>> {
    let hwnd = system_handle(window.hwnd()?.0);
    let menu = hwnd.as_ref().and_then(|hwnd| hwnd.GetSystemMenu(false));
    // None has gone without its window, which then needs no menu.
    let (Some(hwnd), Some(menu)) = (hwnd, menu) else {
        return Ok(());
    };
    let (app, label) = (window.app_handle().clone(), window.label().to_owned());
    let instance = instance.clone();
    let items = RefCell::new(Items::default());
    let heard = move |what| match what {
        SystemMenu::Opens => {
            // Out of it meanwhile, as the system may call back.
            let mut ours = items.take();
            if let Err(error) = ours.fill(&app, &label, &instance, &menu) {
                tracing::warn!(%instance, %error, "a window's system menu is not whole");
            }
            items.replace(ours);
        }
        SystemMenu::Picked(id) => {
            if let Some((_, what)) = items.borrow().picks.iter().find(|(item, _)| *item == id) {
                app.state::<Arc<Reports>>()
                    .add(instance.clone(), News::Picked(what.clone()));
            }
        }
    };
    Ok(on_system_menu(hwnd.ptr().addr(), heard)?)
}

/// Our items in a system menu.
#[derive(Default)]
struct Items {
    /// What the user picks with each, by its id.
    picks: Vec<(u16, MenuPick)>,
    /// How many the system menu itself has, with the line above them. The rest are in menus of those.
    count: u32,
}

impl Items {
    /// Has `menu`, that of the window of `instance`, labelled `label`, end with our items as they are
    /// now, and no others of ours.
    fn fill<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        label: &str,
        instance: &InstanceId,
        menu: &HMENU,
    ) -> SysResult<()> {
        self.remove(menu)?;
        let channels = app.state::<DeskFrame>().look(label);
        let channels = channels.and_then(|look| look.menu);
        let snap = snapping::menu(app);
        if channels.is_none() && snap.is_none() {
            return Ok(());
        }
        let before = menu.GetMenuItemCount()?;
        let mut added = menu.AppendMenu(co::MF::SEPARATOR, IdMenu::Id(LINE), BmpPtrStr::None);
        if let Some(channels) = &channels {
            added = added.and_then(|()| self.add_channels(menu, channels));
        }
        if let Some(snap) = &snap {
            let others = snapping::others_by_title(app, instance);
            let is_in_group = snapping::is_in_group(app, instance);
            added = added.and_then(|()| self.add_snapping(menu, snap, others, is_in_group));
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

    /// Adds an item to the end of `menu` that says `says`.
    fn add(&mut self, menu: &HMENU, state: co::MF, says: &str, what: MenuPick) -> SysResult<()> {
        // There are ids for more windows than a desk may have.
        let Some(id) = ids().nth(self.picks.len()) else {
            return Ok(());
        };
        self.picks.push((id, what));
        menu.AppendMenu(
            co::MF::STRING | state,
            IdMenu::Id(id),
            BmpPtrStr::from_str(says),
        )
    }

    fn add_channels(&mut self, menu: &HMENU, channels: &ChannelMenu) -> SysResult<()> {
        let within = HMENU::CreatePopupMenu()?;
        for (at, (channel, name)) in (0..).zip(&channels.channels) {
            let what = MenuPick::Channel(channel.clone());
            self.add(&within, co::MF::ENABLED, &shown(name), what)?;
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
                self.add(&sides, co::MF::ENABLED, says, MenuPick::SnapTo { to, side })?;
            }
            add_menu(&within, co::MF::ENABLED, &shown(&title), &sides)?;
        }
        add_menu(menu, only_if(has_others), &snap.title, &within)?;
        let leaves = MenuPick::LeaveGroup;
        self.add(menu, only_if(is_in_group), &snap.leave, leaves)
    }
}

/// The state of an item that the user can pick only if it `is_possible`.
const fn only_if(is_possible: bool) -> co::MF {
    if is_possible {
        co::MF::ENABLED
    } else {
        co::MF::GRAYED
    }
}

/// Adds the menu `within` to the end of `menu`, which it belongs to from then on.
fn add_menu(menu: &HMENU, state: co::MF, title: &str, within: &HMENU) -> SysResult<()> {
    menu.AppendMenu(
        co::MF::POPUP | state,
        IdMenu::Menu(within),
        BmpPtrStr::from_str(title),
    )
}
