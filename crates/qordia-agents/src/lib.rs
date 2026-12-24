//! What the desk's agents may do. An agent is an app whose manifest entry has an `agent` section:
//! a program that a language model drives. This crate has the [`Catalogue`] of the tools there are,
//! each agent's [`Grant`], what each platform command and FDC3 request asks for, the [`Calls`] an
//! agent has left in a minute, and the [`Approvals`] that agents wait for and were given.
//!
//! Domain crate: pure Rust with no I/O. The runtime asks it about every call an agent makes, and
//! before the desktop agent gives an agent a context.
#![forbid(unsafe_code)]

mod act;
mod approvals;
mod calls;
mod catalogue;
mod grant;
mod quoting;
mod refusal;

pub use act::{Act, Scope};
pub use approvals::{APPROVAL_WAIT, Approvals, Waiting, Wish};
pub use calls::Calls;
pub use catalogue::{Catalogue, Does, Tool};
pub use grant::{Approving, Asked, Grant, Permit};
pub use quoting::{fields, quoted};
pub use refusal::Refusal;
