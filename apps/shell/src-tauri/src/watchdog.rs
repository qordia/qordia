//! Has the runtime started again if it crashes or its event loop hangs, on Windows
//! (docs/resilience.md).

use std::sync::Arc;

use qordia_adapter_audit::{BEAT, Watched, watch};
use qordia_adapter_tauri::{desk_ends, while_responsive};
use tauri::{AppHandle, Manager, RunEvent};

/// Has a process of its own watch the desk that `app` runs.
pub(crate) fn start(app: &AppHandle) {
    let Some(watched) = watch().map(Arc::new) else {
        return;
    };
    app.manage(Arc::clone(&watched));
    while_responsive(app, BEAT, move || watched.beat());
}

/// Tells that process that the desk ends, if `event` says so.
pub(crate) fn hear(app: &AppHandle, event: &RunEvent) {
    if desk_ends(event)
        && let Some(watched) = app.try_state::<Arc<Watched>>()
    {
        watched.leave();
    }
}
