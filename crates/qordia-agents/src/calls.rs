//! How often each agent uses tools, and asks models and MCP servers.

use core::time::Duration;
use std::collections::BTreeMap;

use qordia_core::{AppId, Limit, Timestamp};

use crate::approvals::Permit;
use crate::catalogue::Tool;
use crate::grant::Grant;
use crate::refusal::Refusal;

/// How long a call counts.
const WITHIN: Duration = Duration::from_mins(1);

/// When each agent made its latest calls, at most [`Limit::AgentCallsPerMinute`] of each, and its
/// latest requests through the gateway, at most [`Limit::GatewayRequestsPerMinute`].
#[derive(Debug, Default)]
pub struct Calls {
    tools: Lately,
    requests: Lately,
}

/// When each agent did something in the last minute.
#[derive(Debug, Default)]
struct Lately(BTreeMap<AppId, Vec<Timestamp>>);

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
        if !self.tools.count(app, Limit::AgentCallsPerMinute, now) {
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
        self.tools.count(app, Limit::AgentCallsPerMinute, now);
    }

    /// Counts a request that `app` makes through the gateway at `now`, whatever it asks for.
    ///
    /// # Errors
    ///
    /// [`Refusal::TooManyRequests`] when it has made all it may in the last minute.
    pub fn request(&mut self, app: &AppId, now: Timestamp) -> Result<(), Refusal> {
        let counts = self
            .requests
            .count(app, Limit::GatewayRequestsPerMinute, now);
        counts.then_some(()).ok_or(Refusal::TooManyRequests)
    }
}

impl Lately {
    /// Counts what `app` does at `now`. False when it has done that as often in the last minute as
    /// `limit` lets it, and then this does not count.
    fn count(&mut self, app: &AppId, limit: Limit, now: Timestamp) -> bool {
        let made = self.0.entry(app.clone()).or_default();
        // One in the future is from before the clock was set back.
        made.retain(|made| *made <= now && now.saturating_since(*made) < WITHIN);
        let counts = limit.check(made.len() + 1).is_ok();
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

    const LIMIT: Limit = Limit::AgentCallsPerMinute;
    const START: Timestamp = Timestamp::from_millis(1_000_000_000);

    fn agent(id: &str) -> AppId {
        AppId::parse(id).unwrap()
    }

    #[test]
    fn each_agent_has_its_calls_a_minute() {
        let mut calls = Lately::default();
        let (one, other) = (agent("one"), agent("other"));
        for _ in 0..LIMIT.max() {
            assert!(calls.count(&one, LIMIT, START));
        }
        let later = |seconds| START.saturating_add(Duration::from_secs(seconds));
        assert!(!calls.count(&one, LIMIT, START));
        assert!(!calls.count(&one, LIMIT, later(59)));
        assert!(calls.count(&other, LIMIT, later(59)));
        assert!(
            calls.count(&one, LIMIT, later(60)),
            "the first no longer count"
        );
    }

    #[test]
    fn requests_through_the_gateway_count_apart_from_tools() {
        let (mut calls, one) = (Calls::default(), agent("one"));
        for _ in 0..Limit::GatewayRequestsPerMinute.max() {
            assert_eq!(calls.request(&one, START), Ok(()));
        }
        assert_eq!(calls.request(&one, START), Err(Refusal::TooManyRequests));
        assert!(calls.tools.count(&one, LIMIT, START));
    }

    #[test]
    fn a_clock_set_back_uses_up_no_calls() {
        let (mut calls, one) = (Lately::default(), agent("one"));
        while calls.count(&one, LIMIT, START) {}
        assert!(calls.count(&one, LIMIT, START.saturating_sub(Duration::from_secs(1))));
    }

    proptest! {
        #[test]
        fn never_more_than_the_limit_in_any_minute(gaps in prop::collection::vec(0_u64..3_000, 0..300)) {
            let (mut calls, one, mut now) = (Lately::default(), agent("one"), START);
            let mut made = Vec::new();
            for gap in gaps {
                now = now.saturating_add(Duration::from_millis(gap));
                if calls.count(&one, LIMIT, now) {
                    made.push(now);
                }
                let lately = made.iter().filter(|at| now.saturating_since(**at) < WITHIN);
                prop_assert!(lately.count() <= LIMIT.max());
            }
        }
    }
}
