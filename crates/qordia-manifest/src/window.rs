//! An app's windows: their size and session, what users may take out of them, and the fields of a
//! window that an app of `type` `other`, which has none, may not give.

use qordia_types::manifest_v1::{self as record, AppProtection};
use qordia_windows::{Kind, Protection, Size};

use crate::check::given_name;
use crate::error::{Issue, Issues};
use crate::model::{App, AppSource};

/// The size of the app's windows, once its window and session are checked. An app of `type`
/// `other` has no windows, so each of a window's fields it gives is an issue.
pub(crate) fn windows(
    record: &record::App,
    source: Option<&AppSource>,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) -> Option<Size> {
    if source == Some(&AppSource::Bridge) {
        let windowed = [
            ("window", record.window.is_some()),
            ("session", record.session.is_some()),
            ("protection", record.protection.is_some()),
            ("theme", record.theme.is_some()),
        ];
        for (field, given) in windowed {
            if given {
                let problem = format!("an app of `type` `other` has no windows, so no `{field}`");
                issues.push(Issue::new(at(field), problem, "remove it"));
            }
        }
        return Some(Size::DEFAULT);
    }
    let window = record.window.clone().unwrap_or_default();
    let size = window_size(Kind::App, window.width, window.height, &at("window"));
    if let Some(session) = &record.session {
        given_name(
            session,
            &at("session"),
            ("a session", "acme-portal"),
            issues,
        );
    }
    issues.keep(size)
}

/// The initial size of a window of `kind`, from the `width` and `height` of the object at `path`,
/// each [`Size::DEFAULT`]'s when not given.
///
/// # Errors
///
/// An [`Issue`] at `path` when the size is out of range.
pub fn window_size(
    kind: Kind,
    width: Option<i64>,
    height: Option<i64>,
    path: &str,
) -> Result<Size, Issue> {
    let width = width.unwrap_or(i64::from(Size::DEFAULT.width()));
    let height = height.unwrap_or(i64::from(Size::DEFAULT.height()));
    Size::of(kind, width, height).map_err(|error| {
        Issue::new(
            path,
            error.to_string(),
            "change the width or height to fit that range",
        )
    })
}

/// What the manifest lets the user take out of an app's windows.
pub(crate) fn protection(record: Option<&AppProtection>) -> Protection {
    let record = record.cloned().unwrap_or_default();
    Protection {
        capture: record.capture.unwrap_or_default(),
        print: record.print.unwrap_or_default(),
        download: record.download.unwrap_or_default(),
        clipboard: record.clipboard.unwrap_or_default(),
    }
}

/// An issue when `app` shares a session with an app already accepted that differs in what the
/// session has only one of. Their pages share `prefers-color-scheme`, so both or neither take the
/// desk's theme. Each can read what the other keeps, so neither may let the user take out more.
pub(crate) fn clash_in_session(apps: &[App], app: &App, i: usize) -> Option<Issue> {
    let session = app.session.as_ref()?;
    let shares = |other: &&App| other.session.as_ref() == Some(session);
    let other = apps.iter().find(shares)?;
    let differs = if other.themed != app.themed {
        "theme.inject"
    } else if other.protection != app.protection {
        "protection"
    } else {
        return None;
    };
    let problem = format!(
        "`{}` and `{}` share the session `{session}`, but not the same `{differs}`",
        app.id, other.id
    );
    let fix = format!("give both the same `{differs}`, or one of them another session");
    Some(Issue::new(format!("apps[{i}].session"), problem, &fix))
}
