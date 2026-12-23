//! `Approver` over Tauri: the windows in which the user approves what agents do. Each is on top, and
//! never takes the keyboard by itself. It has no capability and no preload, so its page can call
//! nothing, and only it has the page.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use qordia_core::{ApprovalId, lock};
use qordia_types::audit_event_v1::ApprovalAnswer;
use qordia_windows::{ApprovalText, Approver, Clicks};
use tauri::webview::NewWindowResponse;
use tauri::{
    AppHandle, Manager, Runtime, UserAttentionType, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
use url::Url;

use crate::approval_page::{answer_at, label, path};
use crate::brand::Brand;
use crate::desk::with_desk;
use crate::environment::{Profile, build_window};
use crate::theme::THEME_SCHEME;
use crate::{desk, scheme_origin};

/// Shows approvals in windows of `app`, and gives the answers to the runtime that it manages.
#[derive(Debug)]
pub struct ApprovalWindows<R: Runtime> {
    app: AppHandle<R>,
    still: Arc<Still>,
}

impl<R: Runtime> ApprovalWindows<R> {
    /// The approvals of `app`'s desk.
    #[must_use]
    pub fn new(app: AppHandle<R>) -> Self {
        let still = Still {
            since: Instant::now(),
            clicks: Mutex::default(),
        };
        Self {
            app,
            still: Arc::new(still),
        }
    }
}

/// The clicks in all approvals' windows, by the computer's clock.
#[derive(Debug)]
struct Still {
    since: Instant,
    clicks: Mutex<Clicks>,
}

impl Still {
    fn moved(&self) {
        lock(&self.clicks).moved(self.since.elapsed());
    }

    fn counts(&self) -> bool {
        lock(&self.clicks).counts(self.since.elapsed())
    }
}

impl<R: Runtime> Approver for ApprovalWindows<R> {
    fn show(&self, id: &ApprovalId, text: &ApprovalText) {
        let Some(brand) = self.app.try_state::<Brand>() else {
            tracing::warn!(%id, "the desk has no pages to show an approval in");
            return answer(&self.app, id, ApprovalAnswer::Failed);
        };
        brand.pages.ask(id, text);
        let (app, id, title) = (self.app.clone(), id.clone(), text.title.clone());
        let still = Arc::clone(&self.still);
        // Building a window inside an event handler deadlocks on Windows.
        tauri::async_runtime::spawn_blocking(move || {
            let opened = open(&app, &id, &title, &still);
            if let Err(error) = &opened {
                tracing::warn!(%id, %error, "cannot show an approval");
                give(&app, &id, ApprovalAnswer::Failed);
            }
            // It may have ended meanwhile.
            if opened.is_err() || !asks(&app, &id) {
                close(&app, &id);
            }
        });
    }

    fn close(&self, id: &ApprovalId) {
        if let Some(brand) = self.app.try_state::<Brand>() {
            brand.pages.forget_approval(id);
        }
        close(&self.app, id);
    }
}

/// Opens the window of the approval `id`, titled `title`. One that fails may leave the window there.
fn open<R: Runtime>(
    app: &AppHandle<R>,
    id: &ApprovalId,
    title: &str,
    still: &Arc<Still>,
) -> Result<(), String> {
    let page = format!("{}{}", scheme_origin(THEME_SCHEME), path(id));
    let page = Url::parse(&page).map_err(|error| error.to_string())?;
    let takes = answers(app, id, page.clone(), Arc::clone(still));
    let (loads, closes) = (Arc::clone(still), Arc::clone(still));
    let builder = WebviewWindowBuilder::new(app, label(id), WebviewUrl::External(page))
        .title(title)
        .inner_size(520.0, 440.0)
        .min_inner_size(360.0, 320.0)
        .center()
        .always_on_top(true)
        .focused(false)
        .zoom_hotkeys_enabled(cfg!(windows))
        .on_navigation(takes)
        .on_page_load(move |_, _| loads.moved())
        .on_new_window(|_, _| NewWindowResponse::Deny);
    let window = build_window(builder, &Profile::desk(), app)?;
    let (handle, its) = (app.clone(), id.clone());
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            closes.moved();
            answer(&handle, &its, ApprovalAnswer::Closed);
        }
    });
    window
        .request_user_attention(Some(UserAttentionType::Informational))
        .map_err(|error| error.to_string())
}

/// Where the window of the approval `id` may go: to its `page`. It takes the links of its answers and
/// goes nowhere, once all has been `still` for long enough.
fn answers<R: Runtime>(
    app: &AppHandle<R>,
    id: &ApprovalId,
    page: Url,
    still: Arc<Still>,
) -> impl Fn(&Url) -> bool + Send + 'static {
    let (app, id) = (app.clone(), id.clone());
    move |url| {
        if *url == page {
            return true;
        }
        let answered = answer_at(&id, url.path()).filter(|_| url.origin() == page.origin());
        if let Some(answered) = answered
            && still.counts()
        {
            answer(&app, &id, answered);
        }
        false
    }
}

/// Gives the runtime `answer` to the approval `id`, off the event loop.
fn answer<R: Runtime>(app: &AppHandle<R>, id: &ApprovalId, answer: ApprovalAnswer) {
    let id = id.clone();
    with_desk(app, move |desk| desk.answer_approval(&id, answer));
}

/// Gives the runtime `answer` to the approval `id` now. Never on the event loop.
pub(crate) fn give<R: Runtime>(app: &AppHandle<R>, id: &ApprovalId, answer: ApprovalAnswer) {
    if let Some(desk) = desk(app) {
        desk.answer_approval(id, answer);
    }
}

/// Whether the approval `id` still waits.
fn asks<R: Runtime>(app: &AppHandle<R>, id: &ApprovalId) -> bool {
    let brand = app.try_state::<Brand>();
    brand.is_some_and(|brand| brand.pages.asks(id))
}

fn close<R: Runtime>(app: &AppHandle<R>, id: &ApprovalId) {
    let window = app.get_webview_window(&label(id));
    if let Some(Err(error)) = window.as_ref().map(WebviewWindow::destroy) {
        tracing::warn!(%id, %error, "cannot close an approval");
    }
}
