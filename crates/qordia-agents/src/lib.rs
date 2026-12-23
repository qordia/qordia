//! What the desk's agents may do. An agent is an app whose manifest entry has an `agent` section:
//! a program that a language model drives. This crate has the [`Catalogue`] of the tools there are,
//! each agent's [`Grant`], what each platform command and FDC3 request asks for, and the
//! [`Calls`] an agent has left in a minute.
//!
//! Domain crate: pure Rust with no I/O. The runtime asks it about every call an agent makes, and
//! before the desktop agent gives an agent a context.
#![forbid(unsafe_code)]

mod calls;
mod catalogue;
mod grant;
mod refusal;

pub use calls::Calls;
pub use catalogue::{Catalogue, Does, Tool};
pub use grant::{Asked, Grant};
pub use refusal::Refusal;
