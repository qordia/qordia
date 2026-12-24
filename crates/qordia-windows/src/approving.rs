//! The `Approver` port, and what an approval's window says.

use core::time::Duration;

use qordia_core::ApprovalId;

/// The `Approver` port: shows the user what an agent wants to do, in a window of the runtime's own,
/// and takes their answer. The window never takes the keyboard by itself, and no page, module or
/// program can answer in it.
///
/// Neither method blocks or calls back into the runtime. What the user answers, or that the window
/// closed or could not show, comes back through the runtime's `answer_approval`, once.
pub trait Approver: Send + Sync {
    /// Shows the approval `id`, which says `text`.
    fn show(&self, id: &ApprovalId, text: &ApprovalText);

    /// Closes the window of `id`, if it is there. Nothing comes back for it any more.
    fn close(&self, id: &ApprovalId);
}

/// What an approval's window says, in the user's locale. Everything in it is text, none of it HTML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalText {
    /// The locale it is in, such as `fr`.
    pub lang: String,
    /// The window's title, which names the agent.
    pub title: String,
    /// What the agent wants to do.
    pub wants: String,
    /// What comes of it, where that is more than what the agent wants.
    pub then: Option<String>,
    /// What that is about: a label and its value each.
    pub about: Vec<(String, String)>,
    /// What the agent wrote.
    pub written: Option<Written>,
    /// The answer that refuses it.
    pub deny: String,
    /// The answer that allows it this once.
    pub once: String,
    /// The answer that allows it from now on, and what that covers, where the user may give it.
    pub lasting: Option<(String, String)>,
    /// What becomes of it without an answer.
    pub wait: String,
}

/// What an agent wrote, as an approval shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    /// Who wrote it.
    pub by: String,
    /// The first of its fields: a name and a value each.
    pub fields: Vec<(String, String)>,
    /// How many more there are, if any.
    pub more: Option<String>,
}

/// How long nothing happens in the approvals' windows before an answer in one counts.
const STILL: Duration = Duration::from_secs(1);

/// Which clicks on the answers of approvals count, in all their windows together: only one that
/// follows [`STILL`] in which nobody clicked in one and none showed or closed. They open in the same
/// place, so any of that may put another under what the user is clicking on.
#[derive(Debug, Default)]
pub struct Clicks {
    /// When something happened last.
    last: Duration,
}

impl Clicks {
    /// One of the windows showed or closed, `at` this long after the first could.
    pub const fn moved(&mut self, at: Duration) {
        self.last = at;
    }

    /// Whether a click `at` this long after the first window could show counts.
    pub fn counts(&mut self, at: Duration) -> bool {
        let counts = at.saturating_sub(self.last) >= STILL;
        self.last = at;
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_counts_once_a_second_has_passed_without_one() {
        let mut clicks = Clicks::default();
        for (at, counts) in [
            (0, false),
            (999, false),
            (1_998, false),
            (2_998, true),
            // The second of a double click, which the next window gets.
            (3_100, false),
        ] {
            assert_eq!(clicks.counts(Duration::from_millis(at)), counts, "{at}");
        }
    }

    #[test]
    fn a_click_does_not_count_soon_after_a_window_showed_or_closed() {
        let mut clicks = Clicks::default();
        clicks.moved(Duration::from_secs(5));
        assert!(!clicks.counts(Duration::from_millis(5_999)));
        clicks.moved(Duration::from_secs(7));
        assert!(clicks.counts(Duration::from_secs(8)));
    }
}
