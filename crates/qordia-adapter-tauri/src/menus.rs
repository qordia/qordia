//! Menus of the system's, as the desk fills them. On Windows only.

use qordia_core::InstanceId;
use winsafe::{BmpPtrStr, HMENU, IdMenu, SysResult, co};

/// What the user picks with each item that the desk added to a menu, by its id.
pub(crate) struct Picks<T>(Vec<(u16, T)>);

impl<T> Default for Picks<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

/// The ids of the desk's items: multiples of 16, below those of the system's own.
fn ids() -> impl Iterator<Item = u16> {
    (0x0020..0xF000).step_by(16)
}

impl<T> Picks<T> {
    /// Adds an item to the end of `menu` that says `says`.
    pub(crate) fn add(
        &mut self,
        menu: &HMENU,
        state: co::MF,
        says: &str,
        what: T,
    ) -> SysResult<()> {
        // There are ids for more windows than a desk may have.
        let Some(id) = ids().nth(self.0.len()) else {
            return Ok(());
        };
        self.0.push((id, what));
        menu.AppendMenu(
            co::MF::STRING | state,
            IdMenu::Id(id),
            BmpPtrStr::from_str(says),
        )
    }

    /// Adds a menu with the title `title` to the end of `menu`, with an item for each of `windows`, a
    /// window and what it is called. The user cannot open it if there are none.
    pub(crate) fn add_windows(
        &mut self,
        menu: &HMENU,
        title: &str,
        windows: Vec<(InstanceId, String)>,
        picks: impl Fn(InstanceId) -> T,
    ) -> SysResult<()> {
        let (within, state) = (HMENU::CreatePopupMenu()?, only_if(!windows.is_empty()));
        for (window, called) in windows {
            self.add(
                &within,
                co::MF::ENABLED,
                &crate::tray::shown(&called),
                picks(window),
            )?;
        }
        add_menu(menu, state, title, &within)
    }

    /// What the item `id` is for, if it is the desk's.
    pub(crate) fn of(&self, id: u16) -> Option<&T> {
        let mut picks = self.0.iter();
        picks.find(|(item, _)| *item == id).map(|(_, what)| what)
    }
}

/// The state of an item that the user can pick only if it `is_possible`.
pub(crate) const fn only_if(is_possible: bool) -> co::MF {
    if is_possible {
        co::MF::ENABLED
    } else {
        co::MF::GRAYED
    }
}

/// Adds the menu `within` to the end of `menu`, which it belongs to from then on.
pub(crate) fn add_menu(menu: &HMENU, state: co::MF, title: &str, within: &HMENU) -> SysResult<()> {
    menu.AppendMenu(
        co::MF::POPUP | state,
        IdMenu::Menu(within),
        BmpPtrStr::from_str(title),
    )
}
