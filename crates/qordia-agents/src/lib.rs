//! What the desk's agents may do. An agent is an app whose manifest entry has an `agent` section:
//! a program that a language model drives. This crate has the [`Catalogue`] of the tools there are,
//! each agent's [`Grant`], what each platform command and FDC3 request asks for, the [`Calls`] an
//! agent has left in a minute, the [`Approvals`] that agents wait for and were given, the
//! [`Program`] that an agent runs in, and what it asks for [`Outside`] the desk.
//!
//! Domain crate: pure Rust with no I/O. The runtime asks it about every call an agent makes, and
//! before the desktop agent gives an agent a context.
#![forbid(unsafe_code)]

mod act;
mod approvals;
mod calls;
mod catalogue;
mod gateway;
mod grant;
mod native;
mod program;
mod quoting;
mod refusal;

pub use act::{Act, Scope, context_of};
pub use approvals::{APPROVAL_WAIT, Approvals, Approving, Permit, Waiting, Wish};
pub use calls::Calls;
pub use catalogue::{Catalogue, Does, Tool};
pub use gateway::{Method, Outside, OutsideRequest, ReplyReader, UNREAD_WAIT, passed_back};
pub use grant::{Asked, Grant};
pub use native::NativeUse;
pub use program::Program;
pub use quoting::{arguments, fields, quoted, quoted_end};
pub use refusal::Refusal;
