//! What the windows of apps open with.

use qordia_core::{AppId, InstanceId, Timestamp};
use qordia_manifest::{App, AppSource, LocalMode};
use qordia_types::manifest_v1::WindowTitle;
use qordia_windows::{Content, Keyboard, Kind, Size, Spot, Storage, Style, WindowSpec};
use qordia_workspace::UserKey;
use serde_json::Value;

use super::Runtime;
use super::agents::approval_wait;
use super::grouping::Joins;
use super::titling::Title;
use crate::error::RuntimeError;

/// What a new window starts with. What is missing comes from the window system and the manifest.
#[derive(Debug, Default)]
pub(super) struct Start {
    pub(super) spot: Option<Spot>,
    pub(super) size: Option<Size>,
    pub(super) maximised: bool,
    /// Where in its app it opens, if not on the first page.
    pub(super) route: Option<String>,
    /// What its app kept when it was saved.
    pub(super) state: Option<Value>,
    /// The agent that opens it, if one does.
    pub(super) by: Option<AppId>,
    /// The window that it opens with.
    pub(super) joins: Option<Joins>,
}

/// What belongs to a window of an app, or of a module.
pub(super) struct Owned {
    /// Whose session it opened in.
    pub(super) user: UserKey,
    /// As [`Start::route`].
    pub(super) route: Option<String>,
    /// What its app keeps for when it is restored.
    pub(super) state: Option<Value>,
    /// When the desk asked for it, until its page first joins the agent.
    pub(super) asked: Option<Timestamp>,
    /// The window that it opens with.
    pub(super) joins: Option<Joins>,
    /// The title of its page.
    pub(super) title: Title,
}

impl Owned {
    /// What belongs to a window of `user`'s that is not restored.
    pub(super) fn by(user: UserKey) -> Self {
        Self {
            user,
            route: None,
            state: None,
            asked: None,
            joins: None,
            title: Title::default(),
        }
    }
}

impl Runtime {
    /// The window of `app`, as `instance`, where it is to `start`.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Route`] for a route that leaves the app, and [`RuntimeError::NoWindows`] for an
    /// app that runs outside the desk.
    pub(super) fn app_spec(
        &self,
        app: &App,
        instance: &InstanceId,
        start: &Start,
    ) -> Result<WindowSpec, RuntimeError> {
        let is_tab = self.registry().arrangement().tabs(instance).is_some();
        Ok(WindowSpec {
            kind: Kind::App,
            app: app.id.clone(),
            approval_wait: approval_wait(app),
            instance: instance.clone(),
            key: app.key.clone(),
            title: app.title.clone(),
            page_title: app.window_title == WindowTitle::Page,
            content: content(app, start.route.as_deref())?,
            storage: self.storage(app.session.clone()),
            protection: self.protection_of(app.into()),
            copy_notice: self.copy_notice(app.into()),
            spot: start.spot,
            size: start.size.unwrap_or(app.size),
            maximised: start.maximised,
            tab: is_tab || matches!(start.joins, Some(Joins::Frame(_))),
            resizable: app.resizable,
            keyboard: if start.by.is_none() {
                Keyboard::AtOnce
            } else {
                // The user is at work in another.
                Keyboard::Later
            },
            style: Style::NORMAL,
            theme: if app.themed { self.page_theme() } else { None },
            // Apps paint their own pages, as they do anywhere else.
            translucent: false,
        })
    }

    /// Where the pages of an app or module of `session` keep what they store: off the disk when the
    /// desk's layouts and state are.
    pub(super) fn storage(&self, session: Option<String>) -> Storage {
        Storage {
            session,
            private: self.manifest.state().local == LocalMode::Memory,
        }
    }
}

/// What a window of `app` shows at `route`, or on the app's first page.
fn content(app: &App, route: Option<&str>) -> Result<Content, RuntimeError> {
    let source = match route {
        Some(route) => app.source.at(route)?,
        None => app.source.clone(),
    };
    match source {
        AppSource::Remote(url) => Ok(Content::Remote(url)),
        AppSource::Bundle { entry, .. } => Ok(Content::Bundle { path: entry }),
        AppSource::Bridge | AppSource::Native(_) => Err(RuntimeError::NoWindows(app.id.clone())),
    }
}
