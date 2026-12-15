//! Which processes run the pages of which app, for metrics.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::AppId;
use tauri::{AppHandle, Runtime};
#[cfg(windows)]
use {
    crate::{desk, instance_of},
    qordia_core::InstanceId,
    qordia_sys_windows::{PageProcess, main_frame, page_processes},
    std::{sync::mpsc, time::Duration},
    tauri::Manager,
};

/// How long the event loop may take to answer.
#[cfg(windows)]
const ANSWER: Duration = Duration::from_secs(2);

/// Empty: only WebView2 tells which processes run which pages.
#[cfg(not(windows))]
#[must_use]
pub fn app_processes<R: Runtime>(_app: &AppHandle<R>) -> BTreeMap<AppId, BTreeSet<u32>> {
    BTreeMap::new()
}

/// The ids of the processes that run the pages of each app and module with a window, as WebView2
/// tells them. It waits for the event loop, so call it elsewhere. Pages of one site in one session may
/// share a process, which is then in the set of each.
#[cfg(windows)]
#[must_use]
pub fn app_processes<R: Runtime>(app: &AppHandle<R>) -> BTreeMap<AppId, BTreeSet<u32>> {
    let mut processes: BTreeMap<AppId, BTreeSet<u32>> = BTreeMap::new();
    let Some(desk) = desk(app) else {
        return processes;
    };
    let (pages, running) = pages_and_processes(app);
    for PageProcess { page, process } in running {
        let owner = pages
            .get(&page)
            .and_then(|instance| desk.fdc3_app_of(instance).ok());
        if let Some(owner) = owner {
            processes.entry(owner).or_default().insert(process);
        }
    }
    processes
}

/// The main frame of each window of an app or a module, and the processes that run pages. Every
/// webview shares one browser process, so any of them can tell of all.
#[cfg(windows)]
fn pages_and_processes<R: Runtime>(
    app: &AppHandle<R>,
) -> (BTreeMap<u32, InstanceId>, Vec<PageProcess>) {
    let windows = app.webview_windows().into_iter();
    let windows: Vec<_> = windows
        .filter_map(|(label, window)| Some((instance_of(&label)?, window)))
        .collect();
    let Some((_, last)) = windows.last() else {
        return (BTreeMap::new(), Vec::new());
    };
    // A window that closes meanwhile tells nothing. Room for each, as the main thread must not wait.
    let (page, pages) = mpsc::sync_channel(windows.len());
    for (instance, window) in &windows {
        let (page, instance) = (page.clone(), instance.clone());
        let tell = window.with_webview(move |webview| {
            if let Ok(frame) = main_frame(&webview.controller()) {
                page.send((frame, instance)).ok();
            }
        });
        tell.ok();
    }
    let (found, running) = mpsc::sync_channel(1);
    let tell = last.with_webview(move |webview| {
        let heard = move |processes| {
            found.send(processes).ok();
        };
        if let Err(error) = page_processes(&webview.environment(), heard) {
            tracing::debug!(%error, "WebView2 does not tell which processes run which pages");
        }
    });
    tell.ok();
    let running = running.recv_timeout(ANSWER).unwrap_or_default();
    (pages.try_iter().collect(), running)
}
