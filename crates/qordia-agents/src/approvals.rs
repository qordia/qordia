//! The approvals that agents wait for, and what the person at the desk allowed until they sign out.

use core::time::Duration;

use qordia_core::{AppId, ApprovalId, Limit, Timestamp};

use crate::act::Act;
use crate::refusal::Refusal;

/// How long the person at the desk has to answer. After that, the answer is no.
pub const APPROVAL_WAIT: Duration = Duration::from_secs(60);

/// When the person at the desk approves what agents do.
#[derive(Clone, Copy, Debug)]
pub struct Approving {
    /// Whether the desk has anyone to ask. If not, it refuses what needs approval.
    pub person: bool,
    /// Whether tools that read need approval, as those that change something do.
    pub reads: bool,
    /// Whether they may allow an agent the same until they sign out.
    pub lasting: bool,
}

impl Approving {
    /// What a desk does that has a `person` to ask, or none, unless machine policy says otherwise.
    #[must_use]
    pub const fn by(person: bool) -> Self {
        Self {
            person,
            reads: false,
            lasting: true,
        }
    }
}

/// How an agent may use a tool, or come to the desk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permit {
    /// At once.
    Go,
    /// Once the person at the desk approves.
    Ask {
        /// Whether they may allow it until they sign out.
        lasting: bool,
    },
}

/// What an agent wants to do that needs approval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    /// The agent.
    pub agent: AppId,
    /// The tool it uses, if it uses one.
    pub tool: Option<String>,
    /// What that would do.
    pub act: Act,
}

impl Wish {
    fn covers(&self, other: &Self) -> bool {
        self.agent == other.agent && self.tool == other.tool && self.act.covers(&other.act)
    }
}

/// A wish that waits for an answer.
#[derive(Debug)]
pub struct Waiting<H> {
    /// Its approval.
    pub id: ApprovalId,
    /// What it wants to do.
    pub wish: Wish,
    /// Whether the person may allow it until they sign out.
    pub lasting: bool,
    /// When it asked.
    pub since: Timestamp,
    /// What goes on once there is an answer.
    pub held: H,
}

/// The approvals of a desk's agents. `H` is what a desk holds until one is answered.
#[derive(Debug)]
pub struct Approvals<H> {
    waiting: Vec<Waiting<H>>,
    /// What the person allowed until they sign out, each with the approval they gave it in.
    standing: Vec<(Wish, ApprovalId)>,
}

impl<H> Default for Approvals<H> {
    fn default() -> Self {
        Self {
            waiting: Vec::new(),
            standing: Vec::new(),
        }
    }
}

impl<H> Approvals<H> {
    /// Whether the person has to be asked about `wish`, which they may allow until they sign out if
    /// it is `lasting`. Gives the approval in which they did, or `None` to ask them. They may be
    /// `here`, or have left the desk or locked it.
    ///
    /// # Errors
    ///
    /// [`Refusal::SessionEnded`] while they are away, and what [`Self::check_room`] refuses.
    pub fn before_asking(
        &self,
        wish: &Wish,
        lasting: bool,
        here: bool,
    ) -> Result<Option<ApprovalId>, Refusal> {
        if !here {
            return Err(Refusal::SessionEnded);
        }
        let allowed = self.allowed(wish).filter(|_| lasting);
        if allowed.is_none() {
            self.check_room(&wish.agent)?;
        }
        Ok(allowed.cloned())
    }

    /// The approval in which the person allowed `wish` until they sign out, if they did.
    fn allowed(&self, wish: &Wish) -> Option<&ApprovalId> {
        let mut standing = self.standing.iter();
        let (_, id) = standing.find(|(allowed, _)| allowed.covers(wish))?;
        Some(id)
    }

    /// Whether the person may be asked one more thing for `agent`.
    ///
    /// # Errors
    ///
    /// [`Refusal::ApprovalPending`] while `agent` waits for an answer already, or
    /// [`Limit::PendingApprovals`] wait on the desk.
    pub fn check_room(&self, agent: &AppId) -> Result<(), Refusal> {
        let waits = self.waiting.iter().any(|w| w.wish.agent == *agent);
        let full = Limit::PendingApprovals.check(self.waiting.len() + 1);
        if waits || full.is_err() {
            return Err(Refusal::ApprovalPending);
        }
        Ok(())
    }

    /// Has `waiting` wait for an answer, once [`Self::check_room`] says that it may.
    pub fn wait(&mut self, waiting: Waiting<H>) {
        debug_assert!(self.check_room(&waiting.wish.agent).is_ok());
        self.waiting.push(waiting);
    }

    /// Those that wait for an answer.
    #[must_use]
    pub fn waiting(&self) -> &[Waiting<H>] {
        &self.waiting
    }

    /// Takes the one that waits for the approval `id`, if it still does.
    pub fn take(&mut self, id: &ApprovalId) -> Option<Waiting<H>> {
        let place = self.waiting.iter().position(|w| w.id == *id)?;
        Some(self.waiting.remove(place))
    }

    /// Takes those that `picks` accepts.
    pub fn take_those(&mut self, picks: impl Fn(&Waiting<H>) -> bool) -> Vec<Waiting<H>> {
        self.waiting.extract_if(.., |w| picks(w)).collect()
    }

    /// Allows `wish`, and what it covers, until the person signs out, as they said to the approval
    /// `id`. Past [`Limit::StandingGrants`] the oldest goes, so its agent asks again.
    pub fn stand(&mut self, wish: Wish, id: ApprovalId) {
        if self.standing.len() >= Limit::StandingGrants.max() {
            self.standing.remove(0);
        }
        self.standing.push((wish, id));
    }

    /// Takes back what the person allowed until they sign out: all of it, or what they allowed
    /// `agent`.
    pub fn forget(&mut self, agent: Option<&AppId>) {
        self.standing
            .retain(|(wish, _)| agent.is_some_and(|agent| wish.agent != *agent));
    }
}
