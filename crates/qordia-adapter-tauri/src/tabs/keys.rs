//! The keys that go from the page of a tab to another tab, or to the strip.

use qordia_core::InstanceId;
use qordia_types::strip_v1::{TabGoal, TabSwitch};
use qordia_windows::Tabs;
use tauri::{AppHandle, Manager, Runtime};

use super::{is_foreground, known, strip};

/// `switch_tab`: goes where `key` does from the tab `from`, whose page the user pressed it in. One that is
/// not in front, or without the keyboard, had no such key, whatever its page says.
pub(crate) fn switch<R: Runtime>(app: &AppHandle<R>, from: &InstanceId, key: &TabSwitch) {
    let found = {
        let known = known(app);
        let label = known.in_front_of(from);
        label.and_then(|label| Some((label.clone(), known.tabs_in(label)?.clone())))
    };
    let Some((label, tabs)) = found.filter(|(label, _)| is_foreground(app, label)) else {
        return;
    };
    if let Some(to) = goal(&tabs, from, key) {
        strip::enter(app, to);
    } else if key.to == TabGoal::Strip
        && let Some(frame) = app.get_webview_window(&label)
        && let Err(error) = frame.as_ref().set_focus()
    {
        tracing::debug!(label, %error, "the strip does not get the keyboard");
    }
}

/// The one of `tabs` that `key` goes to from `from`.
fn goal<'a>(tabs: &'a Tabs, from: &InstanceId, key: &TabSwitch) -> Option<&'a InstanceId> {
    let windows = tabs.windows();
    let at = windows.iter().position(|tab| tab == from)?;
    let place = match key.to {
        TabGoal::Next => (at + 1) % windows.len(),
        TabGoal::Previous => at.checked_sub(1).unwrap_or(windows.len() - 1),
        TabGoal::Place => usize::try_from(key.index?).ok()?,
        TabGoal::Strip => return None,
    };
    windows.get(place)
}

#[cfg(test)]
mod tests {
    use super::super::plan::tests::{ids, sharing};
    use super::*;

    #[test]
    fn a_key_goes_round_the_tabs_or_to_one_by_its_place() {
        let [a, b, c] = &ids();
        let arrangement = sharing(&[&[a, b, c]]);
        let tabs = arrangement.tabs(a).unwrap();
        let goes = |from, to, index| goal(tabs, from, &TabSwitch { to, index });
        assert_eq!(goes(a, TabGoal::Next, None), Some(b));
        assert_eq!(goes(c, TabGoal::Next, None), Some(a));
        assert_eq!(goes(a, TabGoal::Previous, None), Some(c));
        assert_eq!(goes(c, TabGoal::Previous, None), Some(b));
        assert_eq!(goes(a, TabGoal::Place, Some(2)), Some(c));
        assert_eq!(goes(a, TabGoal::Place, Some(3)), None);
        assert_eq!(goes(a, TabGoal::Place, None), None);
        assert_eq!(goes(a, TabGoal::Strip, None), None);
    }
}
