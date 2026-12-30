//! The titles that windows take from their pages.

use core::time::Duration;

use qordia_core::{InstanceId, Limit, Timestamp, lock};
use qordia_manifest::is_unseen;
use qordia_windows::PageTitle;

use super::Runtime;

/// How long a window keeps a title before its page may give it another.
const KEEPS_TITLE: Duration = Duration::from_secs(1);

/// The title that a window has from its page.
#[derive(Debug, Default)]
pub(super) struct Title {
    /// None if the page gives it none.
    page: Option<PageTitle>,
    /// Whether the window does not show it yet.
    waits: bool,
    /// When the window last took one.
    taken: Option<Timestamp>,
}

impl Title {
    /// Whether the window is to take the title at `now`, which it then has.
    fn take(&mut self, now: Timestamp) -> bool {
        // One taken in the future is from before the clock was set back.
        let is_kept = |taken| taken <= now && now.saturating_since(taken) < KEEPS_TITLE;
        if !self.waits || self.taken.is_some_and(is_kept) {
            return false;
        }
        self.waits = false;
        self.taken = Some(now);
        true
    }
}

impl Runtime {
    /// The page of the window of `instance` calls itself `title`, if anything.
    pub(super) fn page_titled(&self, instance: &InstanceId, title: Option<&PageTitle>) {
        let page = title.and_then(shown);
        let now = self.ports.clock.now();
        let takes = lock(&self.owned).get_mut(instance).is_some_and(|owned| {
            let title = &mut owned.title;
            title.waits |= title.page != page;
            title.page = page;
            title.take(now)
        });
        if takes {
            self.dress(instance);
        }
    }

    /// Gives windows the titles that came too soon after their last.
    pub(super) fn titles_tick(&self) {
        let now = self.ports.clock.now();
        let mut owned = lock(&self.owned);
        let taking = owned.iter_mut().filter_map(|(instance, owned)| {
            let takes = owned.title.take(now);
            takes.then(|| instance.clone())
        });
        let taking: Vec<InstanceId> = taking.collect();
        drop(owned);
        if taking.is_empty() {
            return;
        }
        let signs = self.signs();
        for instance in taking {
            self.dress_with(&instance, &signs);
        }
    }

    /// What the page of the window of `instance` gives it as its title, if anything.
    pub(super) fn page_title(&self, instance: &InstanceId) -> Option<PageTitle> {
        lock(&self.owned).get(instance)?.title.page.clone()
    }
}

/// `title` as a window shows it: with nothing in it that hides or turns the text around it, and cut to
/// size. None if that leaves nothing.
fn shown(title: &PageTitle) -> Option<PageTitle> {
    let seen: String = title.0.chars().filter(|c| !is_unseen(*c)).collect();
    let cut = Limit::PageTitleChars.cut(seen.trim());
    // The cut may be after a space.
    let title = cut.trim_end();
    (!title.is_empty()).then(|| PageTitle(title.to_owned()))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn shown(title: &str) -> Option<String> {
        super::shown(&PageTitle(title.to_owned())).map(|title| title.0)
    }

    #[test]
    fn a_title_is_cut_to_the_most_characters() {
        let longest = "é".repeat(Limit::PageTitleChars.max());
        assert_eq!(shown(&longest).as_ref(), Some(&longest));
        assert_eq!(shown(&format!("{longest}x")), Some(longest));
    }

    #[test]
    fn a_title_hides_nothing() {
        let turned = "Orders \u{202e}fdp.exe\u{0}\u{200b}";
        assert_eq!(shown(turned).as_deref(), Some("Orders fdp.exe"));
        for none in ["", "  ", "\u{202e}\u{feff}\n"] {
            assert_eq!(shown(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_clock_set_back_holds_no_title() {
        let now = Timestamp::from_millis(10_000);
        let mut title = Title {
            waits: true,
            taken: Some(now.saturating_add(Duration::from_millis(1))),
            ..Title::default()
        };
        assert!(title.take(now));
    }

    proptest! {
        #[test]
        fn a_title_shown_is_shown_the_same_again(title in any::<String>()) {
            if let Some(once) = shown(&title) {
                prop_assert!(once.chars().count() <= Limit::PageTitleChars.max());
                prop_assert_eq!(shown(&once), Some(once));
            }
        }
    }
}
