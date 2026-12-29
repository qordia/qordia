//! The menu of user channels in the system menu of an app's window, which opens from the icon in the
//! title bar, by a right click there and with Alt+Space. On Windows only: elsewhere windows have no
//! such menu.

use qordia_core::InstanceId;
use qordia_windows::ChannelMenu;
use tauri::{Runtime, Window};

/// Shows `menu` in the system menu of `window`, of the app window `instance`, in place of the one it
/// has. On the event loop only.
#[cfg(not(windows))]
pub(crate) const fn show<R: Runtime>(_: &Window<R>, _: &InstanceId, _: &ChannelMenu) {}

#[cfg(windows)]
pub(crate) use on_windows::show;

#[cfg(windows)]
mod on_windows {
    use std::error::Error;
    use std::sync::Arc;

    use tauri::Manager;
    use winsafe::{BmpPtrStr, HMENU, HWND, IdMenu, IdPos, SysResult, co};

    use super::{ChannelMenu, InstanceId, Runtime, Window};
    use crate::reports::{News, Reports};
    use crate::tray::shown;

    /// The ids of the menu's items: multiples of 16 below those of the system's own.
    const FIRST: u16 = 0x0100;
    const LAST: u16 = 0x0FF0;

    fn ids() -> impl Iterator<Item = u16> {
        (FIRST..=LAST).step_by(16)
    }

    pub(crate) fn show<R: Runtime>(window: &Window<R>, instance: &InstanceId, menu: &ChannelMenu) {
        if let Err(error) = try_show(window, instance, menu) {
            tracing::warn!(%instance, %error, "a window's system menu has no channels");
        }
    }

    fn try_show<R: Runtime>(
        window: &Window<R>,
        instance: &InstanceId,
        menu: &ChannelMenu,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(hwnd) = crate::showing::system_handle(window.hwnd()?.0)?
            && put(&hwnd, menu)?
        {
            listen(window, &hwnd, instance, menu)?;
        }
        Ok(())
    }

    /// Puts `menu` at the end of the system menu of `hwnd`, and answers whether its items are new.
    /// If it says what it said, only the tick moves, as the user may have it open.
    fn put(hwnd: &HWND, menu: &ChannelMenu) -> SysResult<bool> {
        // None has gone without its window, which then needs no menu.
        let Some(system) = hwnd.GetSystemMenu(false) else {
            return Ok(false);
        };
        let (items, is_new) = match ours(&system)? {
            Some((at, items)) if says(&system, at, &items)? == wanted(menu) => (items, false),
            had => {
                match had {
                    Some((at, _)) => system.DeleteMenu(IdPos::Pos(at))?,
                    None => system.AppendMenu(co::MF::SEPARATOR, IdMenu::None, BmpPtrStr::None)?,
                }
                (add(&system, menu)?, true)
            }
        };
        let on = menu.channels.iter().position(|(id, _)| *id == menu.current);
        if let Some(on) = on.and_then(|on| ids().nth(on)) {
            items.CheckMenuRadioItem(IdPos::Id(FIRST), IdPos::Id(LAST), IdPos::Id(on))?;
        }
        Ok(is_new)
    }

    /// Our menu in the menu `system`, and where it is.
    fn ours(system: &HMENU) -> SysResult<Option<(u32, HMENU)>> {
        let mut menus = (0..system.GetMenuItemCount()?)
            .filter_map(|at| system.GetSubMenu(at).map(|menu| (at, menu)));
        Ok(menus.find(|(_, menu)| menu.GetMenuItemID(0) == Some(FIRST)))
    }

    /// What `items`, the menu at `at` of `system`, and its items say.
    fn says(system: &HMENU, at: u32, items: &HMENU) -> SysResult<Vec<String>> {
        let title = system.GetMenuString(IdPos::Pos(at));
        let each = (0..items.GetMenuItemCount()?).map(|n| items.GetMenuString(IdPos::Pos(n)));
        core::iter::once(title).chain(each).collect()
    }

    /// What `menu` is to say, as [`says`] gives it.
    fn wanted(menu: &ChannelMenu) -> Vec<String> {
        let each = menu.channels.iter().map(|(_, name)| shown(name));
        core::iter::once(menu.title.clone()).chain(each).collect()
    }

    /// Adds `menu` to the end of `system`, which it belongs to from then on.
    fn add(system: &HMENU, menu: &ChannelMenu) -> SysResult<HMENU> {
        let items = HMENU::CreatePopupMenu()?;
        for (id, (_, name)) in ids().zip(&menu.channels) {
            let name = BmpPtrStr::from_str(&shown(name));
            items.AppendMenu(co::MF::STRING, IdMenu::Id(id), name)?;
        }
        let title = BmpPtrStr::from_str(&menu.title);
        system.AppendMenu(co::MF::POPUP, IdMenu::Menu(&items), title)?;
        Ok(items)
    }

    /// Reports what the user picks in `menu`, which `hwnd` has. It runs while the event loop hands out
    /// a message, so it leaves the rest to the thread that reports.
    fn listen<R: Runtime>(
        window: &Window<R>,
        hwnd: &HWND,
        instance: &InstanceId,
        menu: &ChannelMenu,
    ) -> Result<(), qordia_sys_windows::SysError> {
        let reports = Arc::clone(&window.state::<Arc<Reports>>());
        let instance = instance.clone();
        let channels = menu.channels.iter().map(|(channel, _)| channel.clone());
        let channels: Vec<(u16, Option<String>)> = ids().zip(channels).collect();
        qordia_sys_windows::on_system_menu(hwnd.ptr().addr(), move |id| {
            if let Some((_, channel)) = channels.iter().find(|(item, _)| *item == id) {
                reports.add(instance.clone(), News::ChannelPicked(channel.clone()));
            }
        })
    }
}
