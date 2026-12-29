//! How each app window looks: its icon, title and border show which user channel it is on, as the
//! user has them, or its title and colours which agent changed it, and its system menu has the
//! channels. What a user picks there is done as for a channel picker.

use std::sync::atomic::Ordering;

use qordia_core::{InstanceId, lock};
use qordia_fdc3::{user_channel, user_channels};
use qordia_manifest::App;
use qordia_modules::{CHANNEL_BORDER, CHANNEL_ICON, CHANNEL_NAME};
use qordia_windows::{ChannelIcon, ChannelMenu, WindowLook};
use serde_json::Value;

use super::Runtime;
use super::agents::CHANGED;
use super::texts::{Phrase, Texts};

/// The title of a window on the user channel `{channel}`, whose own is `{title}`.
const ON_CHANNEL: Phrase = ("onChannel", "{title} ({channel})");
/// The menu of channels in a window's system menu, with `&` before the letter that picks it, and its
/// item that takes the window off its channel.
const CHANNEL_MENU: Phrase = ("channelMenu", "C&hannel");
const NO_CHANNEL: Phrase = ("noChannel", "No channel");

/// Which signs of its channel a window has.
struct Signs {
    icon: bool,
    name: bool,
    border: bool,
}

impl Runtime {
    /// Has the window of `instance`, if it is an app's and open, look as it is now.
    pub(super) fn dress(&self, instance: &InstanceId) {
        // Held until the host has the look, so the last one asked for is the latest. Taken before the
        // agent, the registry and the session, and never while one is held.
        let _dressing = lock(&self.dressing);
        if self.registry().window(instance).is_err() {
            return;
        }
        let Ok(app) = self.app_of(instance) else {
            return;
        };
        let texts = self.texts();
        let agent = self.marked_by(instance);
        let agent = agent.and_then(|by| self.any_app(&by).ok());
        let channel = self.channel_of(instance).filter(|_| app.shows_channel);
        let look = look(&texts, app, agent, channel, &self.signs());
        if let Err(error) = self.ports.host.dress(instance, look) {
            tracing::warn!(%instance, %error, "cannot change how a window looks");
        }
    }

    /// The signs of its channel that the user has each window show, which hold while the desk is
    /// locked, as the desk is still theirs.
    fn signs(&self) -> Signs {
        let owner = self.owner();
        let is_on = |name| {
            let value = self.own_value_for(name, owner.clone());
            value.as_ref().and_then(Value::as_bool).unwrap_or_default()
        };
        Signs {
            icon: is_on(CHANNEL_ICON),
            name: is_on(CHANNEL_NAME),
            border: is_on(CHANNEL_BORDER),
        }
    }

    /// The settings of the desk's look may be other ones now, as those of another user or team: shows
    /// what they say.
    pub(super) fn looks_changed(&self) {
        self.theme_changed();
        self.redress_soon();
    }

    /// Has every app window dressed again in the next tick, as the user's locale or settings may have
    /// changed. Not at once: the broker may be held here, and the agent is never taken while it is.
    pub(super) fn redress_soon(&self) {
        self.redress.store(true, Ordering::Relaxed);
    }

    /// Dresses every app window again, if that is due.
    pub(super) fn dress_tick(&self) {
        if self.redress.swap(false, Ordering::Relaxed) {
            self.snap_as_set();
            for instance in self.instances_of(|_| true) {
                self.dress(&instance);
            }
        }
    }

    /// The user picked `channel` in the system menu of the window of `instance`.
    pub(super) fn channel_picked(&self, instance: &InstanceId, channel: Option<&str>) {
        if let Err(error) = self.join_channel(instance, channel) {
            tracing::warn!(%instance, %error, "a window stays on its channel");
        }
    }
}

/// How a window of `app` looks on the user channel `channel`, if it is on one that it shows, with
/// `signs` of it. If the agent `agent` changed it, its title and colours say that instead.
fn look(
    texts: &Texts<'_>,
    app: &App,
    agent: Option<&App>,
    channel: Option<String>,
    signs: &Signs,
) -> WindowLook {
    let title = app.title.as_str();
    let on = channel.as_deref().and_then(user_channel);
    let title = match (agent, on.filter(|_| signs.name)) {
        (Some(agent), _) => texts.phrase(CHANGED, &[("title", title), ("agent", &agent.title)]),
        (None, Some(on)) => texts.phrase(ON_CHANNEL, &[("title", title), ("channel", on.name)]),
        (None, None) => title.to_owned(),
    };
    WindowLook {
        title,
        by_agent: agent.is_some(),
        icon: on.filter(|_| signs.icon).map(|on| ChannelIcon {
            color: on.color,
            glyph: on.glyph,
        }),
        border: on
            .filter(|_| signs.border && agent.is_none())
            .map(|on| on.color),
        menu: app.shows_channel.then(|| menu(texts, channel)),
    }
}

/// The menu of user channels for a window on `current`, or on none.
fn menu(texts: &Texts<'_>, current: Option<String>) -> ChannelMenu {
    let none = (None, texts.phrase(NO_CHANNEL, &[]));
    let user = user_channels().iter();
    let user = user.map(|channel| (Some(channel.id.to_owned()), channel.name.to_owned()));
    ChannelMenu {
        title: texts.phrase(CHANNEL_MENU, &[]),
        channels: core::iter::once(none).chain(user).collect(),
        current,
    }
}
