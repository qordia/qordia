//! What the windows are called that the user may snap one to.

use qordia_core::InstanceId;
use tauri::{AppHandle, Runtime};

use super::{Shown, all_shown};

/// The windows that the one of `instance` can go to, from left to right, each with a title of its own.
/// None unless it can be of a group itself.
pub(crate) fn others_by_title<R: Runtime>(
    app: &AppHandle<R>,
    instance: &InstanceId,
) -> Vec<(InstanceId, String)> {
    let (own, mut others): (Vec<_>, Vec<_>) = all_shown(app)
        .filter(Shown::may_join)
        .partition(|shown| shown.instance == *instance);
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
