//! Windows that share a frame as its tabs: whether they can, as the settings have it, and what the user
//! and apps ask of one.

use qordia_core::{InstanceId, lock};
use qordia_modules::{TAB_CLOSE_BUTTONS, TABS};
use qordia_permissions::Principal;
use qordia_windows::{Position, Spot, TabAsk, TabText, Tabbing, Tabs};

use super::Runtime;
use crate::error::RuntimeError;
use crate::runtime::texts::{Phrase, Texts};

/// What the strip of a frame says to a screen reader, and of the button that closes a tab.
const TAB_STRIP: Phrase = ("tabStrip", "Tabs");
const CLOSE_TAB: Phrase = ("closeTab", "Close");
/// The menu of a tab, in which `&` comes before the letter that picks an item.
const TAB_OUT: Phrase = ("tabOut", "Move to a &new window");
const TAB_LEFT: Phrase = ("tabLeft", "Move &left");
const TAB_RIGHT: Phrase = ("tabRight", "Move &right");
const TAB_ONTO: Phrase = ("tabOnto", "Move to &window");
const TAB_SHUT: Phrase = ("tabClose", "&Close");
/// In the system menu of a window, the menu of those it can share a frame with.
const TAB_WITH: Phrase = ("tabWith", "&Tab with");

impl Runtime {
    /// Whether windows can share a frame, as the settings have it now and on this host.
    pub(super) fn has_tabs(&self) -> bool {
        self.ports.host.snaps() && self.is_on(TABS)
    }

    /// Has windows share frames as the settings have it. If they no longer do, each gets its own back.
    pub(super) fn share_as_set(&self) {
        let how = self.has_tabs().then(|| {
            let texts = self.texts();
            Tabbing {
                close_buttons: self.is_on(TAB_CLOSE_BUTTONS),
                text: tab_text(self.own_lang(&texts), &texts),
            }
        });
        let mut grouping = lock(&self.grouping);
        if how.is_none() {
            self.registry().unshare();
            self.tell_groups(&mut grouping);
        }
        self.ports.host.set_tabs(how);
    }

    /// Whether `who`, which may control the window of `instance`, may also control all that share its frame:
    /// what moves that moves them all.
    pub(in crate::runtime) fn check_frame(
        &self,
        who: Principal<'_>,
        instance: &InstanceId,
    ) -> Result<(), RuntimeError> {
        let tabs = self.registry().arrangement().tabs(instance).cloned();
        let mut tabs = tabs.iter().flat_map(Tabs::windows);
        if tabs.all(|tab| self.check_control(who, tab).is_ok()) {
            Ok(())
        } else {
            Err(RuntimeError::SharedFrame)
        }
    }

    /// Makes the window of `instance` a tab of the frame of `onto`, in front, at `index` or last.
    pub(in crate::runtime) fn tab(
        &self,
        instance: &InstanceId,
        onto: &InstanceId,
        index: Option<usize>,
    ) -> Result<(), RuntimeError> {
        if !self.has_tabs() {
            return Err(RuntimeError::NoTabs);
        }
        if self.is_fixed(instance) || self.is_fixed(onto) {
            return Err(RuntimeError::FixedSize);
        }
        let mut grouping = lock(&self.grouping);
        grouping.is_free()?;
        self.registry().tab(instance, onto, index)?;
        self.rearranged(&mut grouping, onto);
        Ok(())
    }

    /// Takes the window of `instance` out of the frame it shares, if it does. It goes to `position`, or a
    /// little aside from that frame.
    pub(in crate::runtime) fn untab(
        &self,
        instance: &InstanceId,
        position: Option<Position>,
    ) -> Result<(), RuntimeError> {
        let monitors = self.monitors_now();
        let mut grouping = lock(&self.grouping);
        grouping.is_free()?;
        let mut registry = self.registry();
        let aside = Spot::Corner(registry.window(instance)?.apart(&monitors));
        registry.untab(instance);
        drop(registry);
        let spot = position.map_or(aside, Spot::Position);
        self.tell_of_groups(&mut grouping, Some((instance, spot)));
        self.rearranged(&mut grouping, instance);
        Ok(())
    }

    /// Brings the window of `instance` to the front of the frame it shares, if it does.
    pub(in crate::runtime) fn show_tab(&self, instance: &InstanceId) {
        let mut grouping = lock(&self.grouping);
        let mut registry = self.registry();
        if registry.arrangement().front(instance) != instance {
            registry.show(instance);
            drop(registry);
            self.tell_groups(&mut grouping);
        }
    }

    /// The user asked `what` of the window of `instance`.
    pub(in crate::runtime) fn tab_asked(&self, instance: &InstanceId, what: &TabAsk) {
        let done = match what {
            TabAsk::Show => {
                self.show_tab(instance);
                Ok(())
            }
            TabAsk::Place(index) => self.tab(instance, instance, Some(*index)),
            TabAsk::Onto(onto) => self.tab(instance, onto, None),
            TabAsk::Out => self.untab(instance, None),
        };
        if let Err(error) = done {
            tracing::info!(%instance, %error, "a window stays in its frame");
        }
    }

    /// The window of `instance` has opened, hidden, as it was to be a tab: of the frame of `onto`, or of one
    /// that its layout has. If it cannot be one, it shows on its own. Answers whether it is one.
    pub(in crate::runtime) fn tab_or_show(
        &self,
        instance: &InstanceId,
        onto: Option<&InstanceId>,
    ) -> bool {
        if let Some(onto) = onto
            && let Err(error) = self.tab(instance, onto, None)
        {
            tracing::info!(%instance, %onto, %error, "a window opens on its own");
        }
        let is_tab = self.registry().arrangement().tabs(instance).is_some();
        if !is_tab && let Err(error) = self.ports.host.show(instance, true) {
            tracing::warn!(%instance, %error, "cannot show a window");
        }
        is_tab
    }

    /// The host cannot show the window of `instance` as a tab.
    pub(in crate::runtime) fn not_tab(&self, instance: &InstanceId) {
        tracing::warn!(%instance, "a window cannot share a frame");
        let mut grouping = lock(&self.grouping);
        self.registry().untab(instance);
        self.rearranged(&mut grouping, instance);
    }
}

fn tab_text(lang: String, texts: &Texts<'_>) -> TabText {
    let say = |phrase| texts.phrase(phrase, &[]);
    TabText {
        lang,
        tabs: say(TAB_STRIP),
        close: say(CLOSE_TAB),
        out: say(TAB_OUT),
        left: say(TAB_LEFT),
        right: say(TAB_RIGHT),
        onto: say(TAB_ONTO),
        shut: say(TAB_SHUT),
        with: say(TAB_WITH),
    }
}
