//! Saved desks and state: where they are kept, which of two edits wins, and how they sync with a
//! state service, behind the `StateStore` port.
//!
//! Domain crate: pure Rust with no Tauri, no I/O and no async runtime.
#![forbid(unsafe_code)]

mod key;
mod layouts;
mod place;
mod published;
mod revision;
mod save;
mod segment;
mod setting;
mod snapshot;
mod state;
mod store;
mod sync;
mod team;

#[cfg(any(test, feature = "fakes"))]
pub mod fakes;

pub use key::Key;
pub use layouts::Layouts;
pub use place::{Kind, Owner, Place, PlatformId, PlatformKind, SyncedKind, UserKey};
pub use published::TeamWorkspace;
pub use save::{Documents, put};
pub use segment::{from_segment, to_segment};
pub use setting::{SettingKey, SettingOf};
pub use snapshot::{VERSION, open};
pub use state::{StateKey, StateOf};
pub use store::{
    Etag, Expected, Page, StateStore, StoreError, Stored, check_value, decode, encode,
};
pub use sync::{Report, sync};
pub use team::{Member, list_first, read_first};
