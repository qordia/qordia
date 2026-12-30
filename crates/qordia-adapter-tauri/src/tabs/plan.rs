//! What is to be done for the frames to be as the runtime said last.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::{InstanceId, Retries};
use qordia_types::strip_v1::{StripMenu, StripState};
use qordia_windows::{Arrangement, Out, Tabbing, Tabs};
use tauri::ipc::Channel;

use crate::strip_page::LABEL;

/// What the adapter knows of the windows that share frames.
#[derive(Default)]
pub(super) struct Known {
    /// How tabs behave, while there may be any.
    pub(super) how: Option<Tabbing>,
    /// The windows of apps that are there to have their pages lent.
    pub(super) open: BTreeSet<InstanceId>,
    /// Those whose first page still loads.
    pub(super) loading: BTreeSet<InstanceId>,
    /// Those that stay hidden until they are tabs.
    pub(super) waiting: BTreeSet<InstanceId>,
    /// Those that are closing or gone, though the runtime may not have heard of it yet.
    pub(super) closing: BTreeSet<InstanceId>,
    /// Those that are to stay out of screenshots.
    pub(super) protected: BTreeSet<InstanceId>,
    /// Those that shared a frame when the frames were last as the runtime said.
    tabbed: BTreeSet<InstanceId>,
    /// The frame that has the page of each.
    pub(super) lent: BTreeMap<InstanceId, String>,
    /// The windows whose pages have something on the full screen.
    pub(super) full: BTreeSet<InstanceId>,
    /// The frames, by their labels.
    pub(super) frames: BTreeMap<String, Frame>,
    /// How many frames there have been.
    made: u64,
    /// The window that left its frame last, and where to, until it is there.
    pub(super) out: Option<(InstanceId, Out)>,
    /// The window whose page the user wants the keyboard in.
    pub(super) wanted: Option<InstanceId>,
    /// Whether a frame could not be made, since the frames were last as the runtime said.
    pub(super) has_failed: bool,
    /// The tab whose menu the user asked for.
    pub(super) menu: Option<(InstanceId, StripMenu)>,
}

/// A window that shows the pages of apps, one at a time.
#[derive(Default)]
pub(super) struct Frame {
    /// The way to its strip, once that has loaded.
    pub(super) strip: Option<Channel<StripState>>,
    /// Whether it is kept out of screenshots.
    pub(super) is_protected: bool,
    /// Whether it is where its tabs are to show.
    pub(super) is_placed: bool,
    /// The tabs that it is for. None while it waits for some.
    pub(super) tabs: Option<Tabs>,
    /// The window whose page is in front.
    pub(super) front: Option<InstanceId>,
    /// The middle of each tab in its strip, in physical pixels from its left edge.
    pub(super) middles: Vec<i32>,
    /// The place that the window would get among its tabs which the user holds over them.
    pub(super) drop_at: Option<u32>,
    /// What its strip shows.
    pub(super) told: Option<StripState>,
    /// How often its strip has loaded again after it failed.
    pub(super) retries: Retries,
    /// Why it is of no use to other tabs, if it is not.
    pub(super) lost: Option<Lost>,
}

/// Why a frame is of no use any more.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lost {
    /// Its page and those in it ended with the browser process. Another is to take its place.
    Ended,
    /// Its strip goes on failing. Its tabs leave it.
    Failing,
}

/// What is to be done.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Plan {
    /// The frames that show tabs, and which.
    pub(super) frames: Vec<(String, Tabs)>,
    /// The windows that no longer share one, and where each goes, if not where its frame is.
    pub(super) leaving: Vec<(InstanceId, Option<Out>)>,
    /// The frames that show none, and are done with.
    pub(super) idle: Vec<String>,
    /// The one that waits for the next tabs while windows can share frames, as making one takes too long under
    /// a pointer.
    pub(super) spare: Option<String>,
    /// Whether that one is still to be made. It is not while the pages of apps load or are to be made again, or
    /// tabs still wait for a frame of their own.
    pub(super) is_short: bool,
    /// The tabs that are to have a frame that is still to be made.
    pub(super) missing: Vec<Tabs>,
}

impl Frame {
    /// The place among its tabs of what the user drops `across` pixels from its left edge. None while it shows
    /// no tabs.
    pub(super) fn place_at(&self, across: i32) -> Option<usize> {
        let (first, last) = (*self.middles.first()?, *self.middles.last()?);
        let is_past = |middle: i32| {
            if first <= last {
                across > middle
            } else {
                // From right to left.
                across < middle
            }
        };
        let past = self.middles.iter().filter(|middle| is_past(**middle));
        Some(past.count())
    }
}

impl Known {
    /// The frame that has the page of `instance`, and its label.
    pub(super) fn frame_of(&self, instance: &InstanceId) -> Option<(&String, &Frame)> {
        self.frames.get_key_value(self.lent.get(instance)?)
    }

    /// The tabs that the frame labelled `label` is for.
    pub(super) fn tabs_in(&self, label: &str) -> Option<&Tabs> {
        self.frames.get(label)?.tabs.as_ref()
    }

    /// The label of the frame that the page of `instance` is in front in.
    pub(super) fn in_front_of(&self, instance: &InstanceId) -> Option<&String> {
        let (label, frame) = self.frame_of(instance)?;
        (frame.front.as_ref() == Some(instance)).then_some(label)
    }

    /// Whether the frame labelled `label` has the page of `instance`.
    pub(super) fn has(&self, label: &str, instance: &InstanceId) -> bool {
        self.lent.get(instance).is_some_and(|at| at == label)
    }

    /// Whether the window of `instance` is hidden, as its page is a tab or is to be one.
    pub(super) fn is_hidden(&self, instance: &InstanceId) -> bool {
        self.lent.contains_key(instance) || self.waiting.contains(instance)
    }

    /// Whether it is, and no frame shows it.
    pub(super) fn waits(&self, instance: &InstanceId) -> bool {
        self.is_hidden(instance) && self.frame_of(instance).is_none()
    }

    /// The frames that ended with the browser process, and the window whose page was in front in each.
    pub(super) fn ended(&self) -> Vec<(String, Option<InstanceId>)> {
        let ended = self
            .frames
            .iter()
            .filter(|(_, frame)| frame.lost == Some(Lost::Ended));
        ended
            .map(|(label, frame)| (label.clone(), frame.front.clone()))
            .collect()
    }

    /// A frame more, whose window is still to be made. Answers its label.
    pub(super) fn add_frame(&mut self) -> String {
        self.made += 1;
        let label = format!("{LABEL}{}", self.made);
        self.frames.insert(label.clone(), Frame::default());
        label
    }

    /// The frame labelled `label` has the page of `instance` now.
    pub(super) fn lends(&mut self, instance: &InstanceId, label: &str) {
        self.waiting.remove(instance);
        self.lent.insert(instance.clone(), label.to_owned());
    }

    /// The page of `instance` is no longer in a frame. Answers the label of the one that had it.
    pub(super) fn returns(&mut self, instance: &InstanceId) -> Option<String> {
        let label = self.lent.remove(instance)?;
        if let Some(frame) = self.frames.get_mut(&label) {
            frame.front.take_if(|front| front == instance);
        }
        Some(label)
    }

    /// Those of `tabs` whose pages the frame labelled `label` can borrow and does not have.
    pub(super) fn newcomers(&self, label: &str, tabs: &Tabs) -> Vec<InstanceId> {
        let windows = tabs.windows().iter();
        let new = windows.filter(|tab| self.open.contains(*tab) && !self.has(label, tab));
        new.cloned().collect()
    }

    /// The window that has the keyboard after `holder`, once all is as in `plan`: one that the user drags out of
    /// its frame, or else `holder` itself, unless it is closing or `is_hidden` says that an app hid it. Then it
    /// is the one in front in its frame, or the last one left of that.
    pub(super) fn heir(
        &self,
        holder: Option<InstanceId>,
        is_hidden: impl Fn(&InstanceId) -> bool,
        plan: &Plan,
    ) -> Option<InstanceId> {
        let mut leaving = plan.leaving.iter();
        if let Some((held, _)) = leaving.find(|(_, out)| *out == Some(Out::Held)) {
            return Some(held.clone());
        }
        let holder = holder?;
        if !self.closing.contains(&holder) && !is_hidden(&holder) {
            return Some(holder);
        }
        let label = self.lent.get(&holder)?;
        let frame = plan.frames.iter().find(|(shows, _)| shows == label);
        if let Some((_, tabs)) = frame {
            return Some(tabs.shown().clone());
        }
        let leaving = plan.leaving.iter().map(|(left, _)| left);
        let mut leaving = leaving.filter(|left| !is_hidden(left));
        let left = leaving.find(|left| self.open.contains(*left) && self.has(label, left));
        left.cloned()
    }

    /// The window of `instance` is closing or gone.
    pub(super) fn closes(&mut self, instance: &InstanceId) {
        self.open.remove(instance);
        self.loading.remove(instance);
        self.waiting.remove(instance);
        self.protected.remove(instance);
        self.closing.insert(instance.clone());
    }

    /// Whether the frame labelled `label` was kept out of screenshots and has no page now that needs it. It
    /// counts as in them from then on.
    pub(super) fn unprotects(&mut self, label: &str) -> bool {
        if self.protected.iter().any(|page| self.has(label, page)) {
            return false;
        }
        let frame = self.frames.get_mut(label);
        frame.is_some_and(|frame| core::mem::take(&mut frame.is_protected))
    }

    /// Notes which frame shows which tabs from now on, so that the windows share frames as `arrangement`
    /// has it, and answers what that takes. A window that is closing is no tab.
    pub(super) fn plan(&mut self, arrangement: &Arrangement) -> Plan {
        self.closing
            .retain(|instance| arrangement.tabs(instance).is_some());
        let mut arrangement = arrangement.clone();
        for instance in &self.closing {
            arrangement.remove(instance);
        }
        let mut free: BTreeSet<String> = self.ready().cloned().collect();
        let (mut frames, mut without) = (Vec::new(), Vec::new());
        for tabs in arrangement.frames() {
            let shows = |label: &&String| self.shows(label, tabs);
            match free.iter().find(shows).cloned() {
                Some(label) => {
                    free.remove(&label);
                    frames.push((label, tabs.clone()));
                }
                None => without.push(tabs.clone()),
            }
        }
        let is_lost = |label: &String| {
            self.frames
                .get(label)
                .is_some_and(|frame| frame.lost.is_some())
        };
        let (lost, mut idle): (Vec<String>, Vec<String>) = free.into_iter().partition(is_lost);
        // Those with nothing to show first, as the pages in the others leave them.
        idle.sort_by_key(|label| !self.lent.values().any(|lent| lent == label));
        let (mut without, others) = (without.into_iter(), idle.len());
        for tabs in without.by_ref().take(others) {
            let Some(label) = idle.pop() else { break };
            if let Some(frame) = self.frames.get_mut(&label) {
                frame.is_placed = false;
            }
            frames.push((label, tabs));
        }
        let building = self.frames.len() - self.ready().count();
        let is_calm = building == 0
            && without.len() == 0
            && self.loading.is_empty()
            && self.ended().is_empty();
        let missing = without.skip(building).collect();
        // The one that no page is still to leave, if there is one.
        let spare = if self.how.is_some() { idle.pop() } else { None };
        idle.extend(lost);
        let has_use = self.how.is_some() && self.open.len() > 1;
        let is_short = spare.is_none() && is_calm && has_use;
        for (label, frame) in &mut self.frames {
            let tabs = frames.iter().find(|(shows, _)| shows == label);
            frame.tabs = tabs.map(|(_, tabs)| tabs.clone());
        }
        Plan {
            frames,
            leaving: self.leaving(&arrangement),
            idle,
            spare,
            is_short,
            missing,
        }
    }

    /// The windows that shared a frame until now and do in `arrangement` no more, with where each goes if the
    /// user or an app said.
    fn leaving(&mut self, arrangement: &Arrangement) -> Vec<(InstanceId, Option<Out>)> {
        let all = arrangement.frames().iter().flat_map(Tabs::windows);
        let before = core::mem::replace(&mut self.tabbed, all.cloned().collect());
        let left = before.difference(&self.tabbed).cloned();
        let with_place = left.map(|left| {
            let out = self.out.take_if(|(out, _)| *out == left);
            (left, out.map(|(_, out)| out))
        });
        with_place.collect()
    }

    /// The frames whose strips have loaded, or never will.
    fn ready(&self) -> impl Iterator<Item = &String> {
        let frames = self.frames.iter();
        let ready = frames.filter(|(_, frame)| frame.strip.is_some() || frame.lost.is_some());
        ready.map(|(label, _)| label)
    }

    /// Whether the frame labelled `label` is the one that shows `tabs` already, though it may show others
    /// or fewer.
    fn shows(&self, label: &String, tabs: &Tabs) -> bool {
        let known_as = tabs.known_as();
        let frame = self.frames.get(label);
        let had = frame.and_then(|frame| frame.tabs.as_ref());
        had.is_some_and(|had| had.known_as() == known_as) || self.has(label, known_as)
    }
}

#[cfg(test)]
pub(super) mod tests;
