//! Which windows belong together in a layout: as it is saved, and as it opens.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::InstanceId;
use qordia_types::workspace_v2::{SavedTabs, SavedWindow};
use qordia_windows::{Corner, Monitor, Saved, Size, restore_together};

use super::Runtime;

/// The windows of a layout that are about to open, each with its instance.
type Opening = [(SavedWindow, InstanceId)];

impl Runtime {
    /// Makes the frames `tabs` of a layout, whose `windows` are about to open. Where windows share none,
    /// each opens alone.
    pub(in crate::runtime) fn share_saved(&self, tabs: &[SavedTabs], windows: &Opening) {
        if !self.has_tabs() {
            return;
        }
        for tabs in tabs {
            let ids = tabs.windows.iter();
            let instances = ids.filter_map(|id| opening(windows, id));
            // One whose size is fixed is no tab.
            let instances = instances.filter(|instance| !self.is_fixed(instance));
            let instances: Vec<InstanceId> = instances.cloned().collect();
            let shown = opening(windows, &tabs.shown);
            self.registry().share(&instances, shown);
        }
    }

    /// Makes the groups `snapped` of a layout, whose `windows` are about to open, some as `tabs`, and answers
    /// where each of those goes that comes back with its group. Where windows do not snap, each opens alone.
    pub(in crate::runtime) fn join_saved(
        &self,
        snapped: &[Vec<String>],
        tabs: &[SavedTabs],
        windows: &Opening,
        monitors: &[Monitor],
    ) -> BTreeMap<InstanceId, (Corner, Size)> {
        let mut places = BTreeMap::new();
        if self.snap_distance().is_none() {
            return places;
        }
        for ids in snapped {
            let group = ids.iter().filter_map(|id| stand_in(tabs, windows, id));
            let group: BTreeSet<&InstanceId> = group.collect();
            let group = windows.iter().filter(|(_, one)| group.contains(one));
            let saved = group.clone().map(|(window, instance)| Saved {
                monitor: &window.monitor,
                bounds: &window.bounds,
                fixed: self.is_fixed(instance),
            });
            let together = restore_together(&saved.collect::<Vec<_>>(), monitors);
            let instances = group.map(|(_, instance)| instance);
            let mut registry = self.registry();
            for (instance, place) in instances.clone().zip(together.into_iter().flatten()) {
                let tabs = registry.arrangement().sharing(instance);
                places.extend(tabs.iter().map(|tab| (tab.clone(), place)));
            }
            registry.join(instances.cloned());
        }
        places
    }

    /// The groups to save with `windows`, and the frames that some of them share, by their ids there.
    pub(in crate::runtime) fn saved_together(
        &self,
        windows: &[SavedWindow],
    ) -> (Vec<Vec<String>>, Vec<SavedTabs>) {
        let registry = self.registry();
        let mut arrangement = registry.arrangement().clone();
        let ids = windows.iter().map(|window| &window.instance_id);
        for (instance, _) in registry.instances() {
            if !ids.clone().any(|id| id == instance.as_str()) {
                arrangement.remove(instance);
            }
        }
        drop(registry);
        let groups = arrangement.groups().iter().map(|group| {
            let in_front = group.iter().map(|one| arrangement.front(one));
            in_front.map(ToString::to_string).collect()
        });
        let frames = arrangement.frames().iter().map(|tabs| SavedTabs {
            windows: tabs.windows().iter().map(ToString::to_string).collect(),
            shown: tabs.shown().to_string(),
        });
        (groups.collect(), frames.collect())
    }
}

/// The instance of the one of `windows` that was saved as `id`.
fn opening<'a>(windows: &'a Opening, id: &str) -> Option<&'a InstanceId> {
    let mut windows = windows.iter();
    let found = windows.find(|(window, _)| window.instance_id == id);
    found.map(|(_, instance)| instance)
}

/// The instance of the one of `windows` that was saved as `id`, or if it does not open, of one that shared
/// its frame.
fn stand_in<'a>(tabs: &[SavedTabs], windows: &'a Opening, id: &String) -> Option<&'a InstanceId> {
    let shared = || tabs.iter().find(|tabs| tabs.windows.contains(id));
    opening(windows, id).or_else(|| {
        let mut others = shared()?.windows.iter();
        others.find_map(|other| opening(windows, other))
    })
}
