//! The desk's local bridge (`Transport` and the runtime's `Bridge` port): a WebSocket on the
//! loopback interface where programs outside the desk, such as Node.js services, join its FDC3
//! desktop agent and call it as a page does (docs/bridge.md).
//!
//! A program says which app it is with a secret that the desk makes fresh each run: one for each
//! app that programs join as, in the bridge file that only the user may read, one for each program
//! of an extension that the desk starts, which joins with it once, and one for each start of a native
//! app that speaks FDC3, which joins with it as that instance while it runs (ADR 0032). The handshake
//! follows
//! the draft FDC3 WebSocket Connection Protocol, through `qordia-fdc3`, as the FDC3 messages after
//! it do. Qordia's own calls go to the runtime with the same checks as a page's.
//!
//! The [`Launcher`] starts the programs of extensions, and those of native apps.
#![forbid(unsafe_code)]

mod arrival;
mod checking;
mod clients;
mod close;
mod connection;
mod desk;
mod file;
mod launcher;
#[cfg(windows)]
mod native;
#[cfg(not(windows))]
#[path = "no_native.rs"]
mod native;
#[cfg(windows)]
mod program;
mod relay;
mod secrets;
mod server;
mod work;

pub use checking::{CheckedNative, check_natives};
pub use clients::Clients;
pub use desk::{Attach, Desk};
pub use file::forget_bridge_file;
pub use launcher::Launcher;
pub use server::{Programs, Server, open};
