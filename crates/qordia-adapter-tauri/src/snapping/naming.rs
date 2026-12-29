//! What the windows are called that the user may snap one to, or have share a frame.

use qordia_core::InstanceId;
use tauri::{AppHandle, Runtime};

use super::{Shown, all_shown, all_visible, arrangement};

/// The windows that the one of `instance` can be snapped to, from left to right, each with a title of its
/// own. None unless it can be of a group itself.
pub(crate) fn others_by_title<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
) -> Vec<(InstanceId, String)> {
    titled(app, instance, all_shown(app).filter(Shown::may_join))
}

/// The windows whose frame the one of `instance` can share, as [`others_by_title`] has them. None if its
/// app has it be of one size, which such a frame would not be.
pub(crate) fn others_to_share<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
) -> Vec<(InstanceId, String)> {
    let may_share = |shown: &Shown<R>| shown.window.is_resizable().unwrap_or(false);
    titled(app, instance, all_visible(app).filter(may_share))
}

/// `windows` but that of `instance`, from left to right, each with a title of its own. None unless that is
/// one of them.
fn titled<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
    windows: impl Iterator<Item = Shown<R>>,
) -> Vec<(InstanceId, String)> {
    let arrangement = arrangement(app);
    let own = arrangement.known_as(instance);
    let (own, mut others): (Vec<_>, Vec<_>) = windows.partition(|shown| shown.instance == *own);
    if own.is_empty() {
        return Vec::new();
    }
    others.sort_unstable_by_key(|other| (other.state.seen.x, other.state.seen.y));
    let title = |other: &Shown<R>| other.window.title().unwrap_or_default();
    let titles: Vec<String> = others.iter().map(title).collect();
    let ids = others.into_iter().map(|other| other.instance);
    ids.zip(numbered(&titles)).collect()
}

/// `titles`, each with a number after it if it is there more than once.
fn numbered(titles: &[String]) -> Vec<String> {
    let numbered = |(at, title): (usize, &String)| {
        let same = |titles: &[String]| titles.iter().filter(|other| *other == title).count();
        if same(titles) == 1 {
            return title.clone();
        }
        let before = titles.split_at(at).0;
        format!("{title} ({})", same(before) + 1)
    };
    titles.iter().enumerate().map(numbered).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_with_the_same_title_are_numbered() {
        let titles = ["Chart", "Blotter", "Chart", "Chart"].map(str::to_owned);
        let numbers = ["Chart (1)", "Blotter", "Chart (2)", "Chart (3)"];
        assert_eq!(numbered(&titles), numbers);
    }
}
