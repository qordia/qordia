//! The windows that the user moves together as they drag one.

use std::collections::BTreeSet;

use qordia_core::InstanceId;
use qordia_windows::{Area, Arrangement, Piece};
use tauri::Runtime;
use winsafe::HWND;

use super::Shown;

/// The windows that move together, and the others that the user sees.
pub(super) struct Group {
    /// The first is the one that they have hold of.
    pub(super) windows: Vec<(InstanceId, HWND)>,
    /// The same ones, in the same order.
    pub(super) pieces: Vec<Piece>,
    /// Where the others are.
    pub(super) others: Vec<Area>,
    /// Those of all these that may be of one group.
    pub(super) shown: Vec<InstanceId>,
    /// The one of `windows` that they have their scale from, and the pixels per inch it had.
    pub(super) scaled: (InstanceId, u32),
}

impl Group {
    /// That of `first`, of `others` as `arrangement` has it.
    pub(super) fn of<R: Runtime>(
        first: Shown<R>,
        others: Vec<Shown<R>>,
        arrangement: &Arrangement,
    ) -> Self {
        // One that is maximised, or that the system snapped, gets its own size back, and is not where
        // its group is.
        let is_away = first.state.is_away() || first.state.aside;
        let group: BTreeSet<InstanceId> = if is_away {
            BTreeSet::new()
        } else {
            arrangement.others(&first.instance).cloned().collect()
        };
        let scaled = arrangement.scaled_by(&first.instance).clone();
        let mut all = Self {
            pieces: vec![first.piece()],
            others: Vec::new(),
            shown: vec![first.instance.clone()],
            scaled: (first.instance.clone(), first.state.corner.dpi),
            windows: vec![(first.instance, first.hwnd)],
        };
        for other in others.into_iter().filter(|other| !other.state.is_away()) {
            let is_of_group = group.contains(&other.instance);
            if is_of_group || other.may_join() {
                all.shown.push(other.instance.clone());
            }
            if !is_of_group {
                all.others.push(other.state.seen);
                continue;
            }
            if other.instance == scaled {
                all.scaled = (other.instance.clone(), other.state.corner.dpi);
            }
            all.pieces.push(other.piece());
            all.windows.push((other.instance, other.hwnd));
        }
        all
    }
}
