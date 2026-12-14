//! Copies that stay in the desk: what the user copies in a window whose [`ClipboardReach`] keeps it.
//! The page gives it to the desk and puts a notice on the system's clipboard in its place. Where the
//! user pastes that notice, the page asks the desk for the copy. Only the window with the keyboard
//! does either, as with the system's clipboard, so no app reads or changes copies behind the user's
//! back.

use qordia_core::{AppId, InstanceId, Limit, json_length, lock};
use qordia_permissions::Principal;
use qordia_types::KeptCopy;
use qordia_types::manifest_v1::ClipboardReach;
use serde::Deserialize;
use serde_json::Value;

use super::Runtime;
use super::calls::read;
use super::texts::OwnText;
use crate::error::RuntimeError;

/// The media type of the text that pastes anywhere.
const PLAIN: &str = "text/plain";

/// What the user copied last in such a window.
pub(super) struct Copied {
    /// The only app or module the user may paste it in, if not all of them.
    only: Option<AppId>,
    copy: KeptCopy,
}

/// The argument of `keep_copy`.
#[derive(Deserialize)]
struct Copy {
    copy: KeptCopy,
}

impl Runtime {
    /// `keep_copy`: keeps what the user copied in `me`, a window of `who`, in place of the last copy.
    /// If it cannot be kept, neither is the last one, which the user would paste in its place.
    pub(super) fn keep_copy(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
        args: &Value,
    ) -> Result<(), RuntimeError> {
        let refused = |why: &str| Err(RuntimeError::BadCall(why.to_owned()));
        let reach = self.protection_of(who).clipboard;
        if !stays(reach) {
            return refused("what the user copies in this window does not stay in the desk");
        }
        self.user()?;
        let may = self.has_keyboard(me);
        let mut copied = lock(&self.copied);
        *copied = None;
        if !may {
            return refused("only the window with the keyboard may keep a copy");
        }
        let mut copy = read::<Copy>(args)?.copy;
        let fits = |copy: &KeptCopy| Limit::CopyBytes.check(json_length(copy));
        if let Err(too_large) = fits(&copy) {
            // Its HTML may be many times its text.
            copy.0.retain(|kind, _| kind == PLAIN);
            if copy.0.is_empty() || fits(&copy).is_err() {
                return Err(too_large.into());
            }
        }
        let only = (reach == ClipboardReach::App).then(|| who.app_id().clone());
        *copied = Some(Copied { only, copy });
        Ok(())
    }

    /// `kept_copy`: the last copy, if they may paste it in `me`, a window of `who`.
    pub(super) fn kept_copy(
        &self,
        me: &InstanceId,
        who: Principal<'_>,
    ) -> Result<Option<KeptCopy>, RuntimeError> {
        self.user()?;
        if !self.has_keyboard(me) {
            return Ok(None);
        }
        let copied = lock(&self.copied);
        let copied = copied.as_ref().filter(|it| {
            let only = it.only.as_ref();
            only.is_none_or(|app| app == who.app_id())
        });
        Ok(copied.map(|it| it.copy.clone()))
    }

    /// What the system's clipboard holds in place of a copy that stays in the desk, if the user may
    /// paste any such copy in a window of `who`: perhaps from an app they get a role for later.
    pub(super) fn copy_notice(&self, who: Principal<'_>) -> Option<String> {
        let reach = |who| self.protection_of(who).clipboard;
        let apps = self.manifest.apps().iter().map(Principal::App);
        let modules = self.all_modules.modules().iter().map(Principal::Module);
        let desks = |it| reach(it) == ClipboardReach::Desk;
        let pastes = stays(reach(who)) || apps.chain(modules).any(desks);
        let notice = || {
            let desk = self.manifest.platform().name.as_str();
            self.own_text(OwnText::CopyStays, &[("desk", desk)])
        };
        pastes.then(|| self.copy_notice.get_or_init(notice).clone())
    }

    /// Forgets what the user copied, as their session ends.
    pub(super) fn forget_copy(&self) {
        *lock(&self.copied) = None;
    }
}

/// Whether copies of this reach go to the desk, not to the system's clipboard.
const fn stays(reach: ClipboardReach) -> bool {
    matches!(reach, ClipboardReach::Desk | ClipboardReach::App)
}
