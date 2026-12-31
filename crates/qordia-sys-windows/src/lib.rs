//! Windows system calls that no safe crate wraps, behind a safe API (ADR 0010).

#[cfg(windows)]
mod app_bar;
#[cfg(windows)]
mod connections;
#[cfg(all(windows, debug_assertions))]
mod crash;
#[cfg(windows)]
mod drag;
#[cfg(windows)]
mod error;
#[cfg(windows)]
mod handle;
#[cfg(windows)]
mod held;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod job;
#[cfg(windows)]
mod lend;
#[cfg(windows)]
mod negotiate;
#[cfg(windows)]
mod pages;
#[cfg(windows)]
mod processes;
#[cfg(windows)]
mod proxy;
#[cfg(windows)]
mod quiet;
#[cfg(windows)]
mod signer;
#[cfg(windows)]
mod still;
#[cfg(windows)]
mod subclass;
#[cfg(windows)]
mod system_menu;
#[cfg(windows)]
mod tops;
#[cfg(windows)]
#[cfg(test)]
mod unseen;
#[cfg(windows)]
#[cfg(test)]
mod waiting;
#[cfg(windows)]
mod webview;
#[cfg(windows)]
mod wide;

#[cfg(windows)]
pub use app_bar::{AppBar, Edge, Rect};
#[cfg(windows)]
pub use connections::process_of;
#[cfg(all(windows, debug_assertions))]
pub use crash::crash;
#[cfg(windows)]
pub use drag::{Drag, drags_outline, is_arranged, on_drag};
#[cfg(windows)]
pub use error::SysError;
#[cfg(windows)]
pub use handle::window;
#[cfg(windows)]
pub use held::HeldFile;
#[cfg(windows)]
pub use icon::BigIcon;
#[cfg(windows)]
pub use job::Job;
#[cfg(windows)]
pub use lend::{FrameNews, Lent, ask_for_menu, lend, on_frame};
#[cfg(windows)]
pub use negotiate::{Negotiate, Package};
#[cfg(windows)]
pub use pages::{PageProcess, main_frame, page_processes};
#[cfg(windows)]
pub use processes::{ProcessFailure, on_process_failed};
#[cfg(windows)]
pub use proxy::{ProxySettings, pac_answer, proxy_settings};
#[cfg(windows)]
pub use quiet::quietly;
#[cfg(windows)]
pub use still::{Still, cut};
#[cfg(windows)]
pub use system_menu::{SystemMenu, on_system_menu};
#[cfg(windows)]
pub use tops::{ask_to_close, bring_to_front, windows_of};
#[cfg(windows)]
pub use webview::{
    WebViewEnvironment, follow_system_scheme, hide_browser_controls, on_full_screen,
};
