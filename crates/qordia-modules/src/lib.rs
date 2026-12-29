//! Modules: what each one is and contributes ([`parse`] reads its `qordia-module.json`), the
//! desk's [`Registry`] of them, which merges their contributions in the desk's order, the
//! interceptor [`Chain`] that each message passes before it is delivered, and the desk's
//! [`Interception`] of messages by the interceptors that listen.
//!
//! Domain crate: pure Rust with no Tauri, no I/O and no async runtime. The runtime loads the
//! files and keeps the time.
#![forbid(unsafe_code)]

mod chain;
mod contributions;
mod desk;
#[cfg(any(test, feature = "fakes"))]
pub mod fakes;
mod id;
mod interception;
mod keys;
mod locks;
mod module;
mod process;
mod registry;
mod resolve;
mod settings;
mod slots;
#[cfg(feature = "tgz")]
mod tgz;

pub use chain::{
    CHAIN_BUDGET, Chain, Expired, Outcome, STOP_TIMEOUT, STRIKES, Step, Stop, Strikes, Verdict,
};
pub use contributions::{Command, Contributions, DockItem};
pub use desk::{
    CHANNEL_BORDER, CHANNEL_ICON, CHANNEL_NAME, LOCALE, SNAP_DISTANCE, SNAP_WINDOWS, SYSTEM_LOCALE,
    TAB_CHANNELS, TAB_CLOSE_BUTTONS, TAB_ICONS, TABS, THEME_MODE,
};
pub use id::{DESK_ID, ModuleId};
pub use interception::{Interception, Question, TimedOut};
pub use keys::key_holder;
pub use locks::{Lock, Locks, setting_id};
pub use module::{MANIFEST_FILE, Module, Runs, Window, parse};
pub use process::{Platform, Process, Program, platform};
pub use qordia_types::module_manifest_v1::{
    InterceptionPoint, Interceptor, NotificationAction, Setting, Slot,
};
pub use registry::{Contributed, Declared, Listed, Loaded, Problem, Registry, Shortcut, Source};
pub use resolve::{admits, engine_problem};
pub use slots::shown_alone;
#[cfg(feature = "tgz")]
pub use tgz::{tgz_files, tgz_files_within};
