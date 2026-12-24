//! How often each agent uses tools.

use core::time::Duration;
use std::collections::BTreeMap;

use qordia_core::{AppId, Limit, Timestamp};

use crate::approvals::Permit;
use crate::catalogue::Tool;
use crate::grant::Grant;
use crate::refusal::Refusal;

/// How long a call counts.
const WITHIN: Duration = Duration::from_mins(1);

/// When each agent made its latest calls, at most [`Limit::AgentCallsPerMinute`] of each.
#[derive(Debug, Default)]
pub struct Calls(BTreeMap<AppId, Vec<Timestamp>>);

impl Calls {
    /// How the agent `app`, which has `grant`, may use `tool` at `now`, while `waiting` of its intents
    /// wait for a result. A use that `grant` refuses counts as a call too.
    ///
    /// # Errors
    ///
    /// The [`Refusal`] when it may not.
    pub fn admit(
        &mut self,
        app: &AppId,
        grant: &Grant,
        tool: &Tool,
        waiting: usize,
        now: Timestamp,
    ) -> Result<Permit, Refusal> {
        if !self.count(app, now) {
            return Err(Refusal::TooManyCalls);
        }
        let permit = grant.check(tool)?;
        if tool.raises() && Limit::AgentIntentsWaiting.check(waiting + 1).is_err() {
            return Err(Refusal::TooManyWaiting);
        }
        Ok(permit)
    }

    /// Counts a call that `app` makes at `now` and that no tool covers.
    pub fn deny(&mut self, app: &AppId, now: Timestamp) {
        self.count(app, now);
    }

    /// Counts a call that `app` makes at `now`. False when it has made all it may in the last
    /// minute, and then the call does not count.
    fn count(&mut self, app: &AppId, now: Timestamp) -> bool {
        let made = self.0.entry(app.clone()).or_default();
        // A call in the future is from before the clock was set back.
        made.retain(|made| *made <= now && now.saturating_since(*made) < WITHIN);
        let counts = Limit::AgentCallsPerMinute.check(made.len() + 1).is_ok();
        if counts {
            made.push(now);
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const START: Timestamp = Timestamp::from_millis(1_000_000_000);

    fn agent(id: &str) -> AppId {
        AppId::parse(id).unwrap()
    }

    #[test]
    fn each_agent_has_its_calls_a_minute() {
        let mut calls = Calls::default();
        let (one, other) = (agent("one"), agent("other"));
        for _ in 0..Limit::AgentCallsPerMinute.max() {
            assert!(calls.count(&one, START));
        }
        let later = |seconds| START.saturating_add(Duration::from_secs(seconds));
        assert!(!calls.count(&one, START));
        assert!(!calls.count(&one, later(59)));
        assert!(calls.count(&other, later(59)));
        assert!(calls.count(&one, later(60)), "the first no longer count");
    }

    #[test]
    fn a_clock_set_back_uses_up_no_calls() {
        let (mut calls, one) = (Calls::default(), agent("one"));
        while calls.count(&one, START) {}
        assert!(calls.count(&one, START.saturating_sub(Duration::from_secs(1))));
    }

    proptest! {
        #[test]
        fn never_more_than_the_limit_in_any_minute(gaps in prop::collection::vec(0_u64..3_000, 0..300)) {
            let (mut calls, one, mut now) = (Calls::default(), agent("one"), START);
            let mut made = Vec::new();
            for gap in gaps {
                now = now.saturating_add(Duration::from_millis(gap));
                if calls.count(&one, now) {
                    made.push(now);
                }
                let lately = made.iter().filter(|at| now.saturating_since(**at) < WITHIN);
                prop_assert!(lately.count() <= Limit::AgentCallsPerMinute.max());
            }
        }
    }
}
