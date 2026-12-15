//! How often to try again what keeps failing.

use core::time::Duration;

use crate::{Limit, Timestamp, backoff};

/// The tries made after something failed, such as a page or the runtime: at most
/// [`Limit::Retries`] in 10 minutes, each after a longer wait, so that what fails every time is
/// left alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Retries(Vec<Timestamp>);

impl Retries {
    /// How long a try counts.
    const WITHIN: Duration = Duration::from_mins(10);
    /// The wait before the first.
    const FIRST: Duration = Duration::from_secs(1);

    /// What failed at `now` is tried again after this wait. `None` once it has had its tries.
    pub fn after_failure(&mut self, now: Timestamp) -> Option<Duration> {
        // A try in the future is from before the clock was set back.
        self.0
            .retain(|tried| *tried <= now && now.saturating_since(*tried) < Self::WITHIN);
        let wait = backoff(Self::FIRST, Limit::Retries.max()).nth(self.0.len())?;
        self.0.push(now);
        Some(wait)
    }

    /// When each was, for a process that goes on counting them.
    #[must_use]
    pub fn tried(&self) -> &[Timestamp] {
        &self.0
    }
}

impl FromIterator<Timestamp> for Retries {
    /// The tries another process counted.
    fn from_iter<T: IntoIterator<Item = Timestamp>>(tried: T) -> Self {
        Self(tried.into_iter().take(Limit::Retries.max()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const START: Timestamp = Timestamp::from_millis(1_000_000_000);

    #[test]
    fn tries_three_times_in_ten_minutes_with_longer_waits() {
        let mut retries = Retries::default();
        let mut failed = |after: u64| {
            let now = START.saturating_add(Duration::from_secs(after));
            retries.after_failure(now).map(|wait| wait.as_secs())
        };
        assert_eq!(
            [failed(0), failed(5), failed(9)],
            [Some(1), Some(2), Some(4)]
        );
        assert_eq!([failed(10), failed(599)], [None, None]);
        // The first no longer counts.
        assert_eq!([failed(600), failed(601)], [Some(4), None]);
        assert_eq!(failed(2000), Some(1));
    }

    #[test]
    fn a_clock_set_back_uses_up_no_tries() {
        let mut retries = Retries::default();
        while retries.after_failure(START).is_some() {}
        let before = START.saturating_sub(Duration::from_hours(1));
        assert_eq!(retries.after_failure(before), Some(Duration::from_secs(1)));
    }

    proptest! {
        #[test]
        fn never_more_than_the_limit_in_any_ten_minutes(gaps in prop::collection::vec(0_u64..400_000, 0..60)) {
            let (mut retries, mut now, mut tried) = (Retries::default(), START, Vec::new());
            for gap in gaps {
                now = now.saturating_add(Duration::from_millis(gap));
                if retries.after_failure(now).is_some() {
                    tried.push(now);
                }
                let lately = tried.iter().filter(|at| now.saturating_since(**at) < Retries::WITHIN);
                prop_assert!(lately.count() <= Limit::Retries.max());
            }
        }
    }
}
