//! Native apps on macOS and Linux, where the desk lists them and starts none yet.

use std::mem;
use std::sync::Mutex;

use qordia_core::{AppId, ErrorCode, InstanceId, lock};
use qordia_manifest::Native;
use qordia_policy::NativeRules;
use qordia_runtime::{Became, News, NotStarted};
use url::Url;

use crate::launcher::Pass;

/// Refuses each native app of the desk.
#[derive(Default)]
pub(crate) struct Natives {
    news: Mutex<Vec<News>>,
}

#[expect(clippy::unused_self, reason = "Windows starts programs")]
impl Natives {
    pub(crate) fn new(_: NativeRules, _: &Url) -> Self {
        Self::default()
    }

    pub(crate) fn find(&self, native: &Native) -> Result<String, NotStarted> {
        Err(not_here(native))
    }

    pub(crate) fn check(&self, app: &AppId, native: &Native) {
        let why = Some(not_here(native).reason);
        lock(&self.news).push(News::Checked(app.clone(), why));
    }

    pub(crate) fn begin(&self, instance: &InstanceId, native: &Native, _: Option<Pass>) {
        let became = Became::Refused(not_here(native));
        lock(&self.news).push(News::Native(instance.clone(), became));
    }

    pub(crate) const fn runs(&self, _: &InstanceId) -> bool {
        false
    }

    pub(crate) const fn front(&self, _: &InstanceId) {}

    pub(crate) const fn ask_to_close(&self, _: &InstanceId, _: bool) {}

    pub(crate) const fn end(&self, _: &InstanceId) {}

    pub(crate) fn news(&self) -> Vec<News> {
        mem::take(&mut lock(&self.news))
    }
}

fn not_here(native: &Native) -> NotStarted {
    NotStarted {
        code: ErrorCode::Unavailable,
        reason: "native apps start only on Windows for now".to_owned(),
        path: native.path.to_string(),
    }
}
