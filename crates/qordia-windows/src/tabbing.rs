//! The tabs of windows that share a frame, as the user sees them, and what they ask of one.

use qordia_core::{InstanceId, Srgb8};

use crate::host::Spot;

/// How tabs behave, while windows can share a frame at all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabbing {
    /// Whether each has a button that closes it.
    pub close_buttons: bool,
    /// What the strip of tabs and the menus say.
    pub text: TabText,
}

/// What the desk says of tabs, in the user's locale. In the menus, each `&` comes before the letter that
/// picks the item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabText {
    /// The locale that they are in.
    pub lang: String,
    /// The name of a frame's strip of tabs, for screen readers.
    pub tabs: String,
    /// What the button of a tab does that closes it.
    pub close: String,
    /// In the menu of a tab, that it leaves its frame.
    pub out: String,
    /// There, that it goes one place to the left.
    pub left: String,
    /// There, that it goes one place to the right.
    pub right: String,
    /// There, the title of the menu of the other windows, whose frames it can go to.
    pub onto: String,
    /// There, that it closes.
    pub shut: String,
    /// The title of the same menu, in the system menu of a window that has a frame of its own.
    pub with: String,
}

/// What the tab of an app's window shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabLook {
    /// Its title.
    pub title: String,
    /// The URL of its app's icon, on the network.
    pub icon: Option<String>,
    /// The name and the colour of its user channel.
    pub channel: Option<(String, Srgb8)>,
}

/// What the user asks of an app's window, as a tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TabAsk {
    /// That it come to the front of its frame.
    Show,
    /// That it go to this place among the tabs of its frame, counted from zero.
    Place(usize),
    /// That it share the frame of this one.
    Onto(InstanceId),
    /// That it leave its frame.
    Out,
    /// That it leave its frame and go on with the pointer, which has hold of its tab.
    Drag,
}

/// Where a window goes that leaves the frame it shares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Out {
    /// There.
    At(Spot),
    /// Under the pointer, which has hold of its title bar from then on.
    Held,
}
