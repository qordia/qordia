//! The application layer: use cases (launch and close apps, load the manifest, drive the FDC3
//! desktop agent) over the domain crates and their ports.
//!
//! It may do file I/O and use an async runtime, but reaches the network, the window system,
//! app pages, the sign-in provider and the time only through ports.
//!
//! It also compiles to WebAssembly, for `@qordia/testing`, without finding and loading the
//! manifest: those need files.
#![forbid(unsafe_code)]

mod activity;
mod error;
mod events;
#[cfg(any(test, feature = "fakes"))]
pub mod fakes;
#[cfg(not(target_arch = "wasm32"))]
mod files;
#[cfg(not(target_arch = "wasm32"))]
mod folders;
#[cfg(not(target_arch = "wasm32"))]
mod icons;
#[cfg(not(target_arch = "wasm32"))]
mod kept;
#[cfg(not(target_arch = "wasm32"))]
mod keys;
#[cfg(not(target_arch = "wasm32"))]
mod load;
mod outbound;
#[cfg(not(target_arch = "wasm32"))]
mod package_files;
#[cfg(not(target_arch = "wasm32"))]
mod pinned;
#[cfg(not(target_arch = "wasm32"))]
mod policy;
mod processes;
#[cfg(not(target_arch = "wasm32"))]
mod programs;
#[cfg(not(target_arch = "wasm32"))]
mod releases;
mod reloading;
mod runtime;
#[cfg(not(target_arch = "wasm32"))]
mod startup;
mod state;
#[cfg(not(target_arch = "wasm32"))]
mod strings;
#[cfg(not(target_arch = "wasm32"))]
mod team;
#[cfg(not(target_arch = "wasm32"))]
mod theme;

pub use error::{RuntimeError, to_platform_error};
pub use events::{Bridge, Event, EventSink, Hotkeys, SystemNotifier};
#[cfg(not(target_arch = "wasm32"))]
pub use files::{ListError, ListedFile, ReadError, inside, list_files, read_file};
#[cfg(not(target_arch = "wasm32"))]
pub use icons::load_category_icons;
#[cfg(not(target_arch = "wasm32"))]
pub use kept::KeptManifests;
#[cfg(not(target_arch = "wasm32"))]
pub use keys::{KeyError, forget_key, keep_key};
#[cfg(not(target_arch = "wasm32"))]
pub use load::{
    Fetch, FetchError, Fetched, LoadError, ModuleFolders, Oversight, Package, desk_pin, load_bytes,
    load_manifest, load_modules, manifest_bytes,
};
pub use outbound::{Credential, Outbound, OutboundError, OutboundId, OutboundReport, Reported};
#[cfg(not(target_arch = "wasm32"))]
pub use pinned::forget_unpinned;
#[cfg(not(target_arch = "wasm32"))]
pub use policy::{admit_runtime, native_rules, read_policy};
pub use processes::{Became, Ended, News, NotStarted, Processes, Program};
#[cfg(not(target_arch = "wasm32"))]
pub use releases::{
    Launched, Opened, Outcome, ReleaseError, Releases, Removal, Runs, Runtimes, Start, Update,
    keep_updated, release_rules,
};
pub use runtime::{
    AUDIT_WAIT, Answer, Caller, Chosen, DeskApp, Joining, OwnText, Ports, Reply, RoleDefaults,
    Runtime, TICK, theme_app_icon,
};
#[cfg(not(target_arch = "wasm32"))]
pub use startup::{
    Installed, KeyChange, LINK_SCHEME, ManifestSource, StartupError, check_apps_flag,
    check_headless, check_headless_modules, dev_flag, diagnostics_file, from_launcher,
    headless_flag, key_change, manifest_source, other_runtime, policy_file, rollback_flag,
    sign_in_link,
};
pub use state::{StateService, StateSync, store_key};
#[cfg(not(target_arch = "wasm32"))]
pub use strings::load_strings;
#[cfg(not(target_arch = "wasm32"))]
pub use team::{Team, load_team, settle};
#[cfg(not(target_arch = "wasm32"))]
pub use theme::load_theme;
