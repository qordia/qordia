//! Shared primitives for every Qordia crate: typed ids, bounded collections, the error model,
//! the `Clock` and `IdGen` ports, and the hard limits.
//!
//! This crate holds no domain logic and performs no I/O. Real `Clock` and `IdGen`
//! implementations live in outer layers; deterministic fakes live behind the `fakes` feature.
#![forbid(unsafe_code)]

mod app;
mod backoff;
mod causes;
mod clock;
mod color;
mod error;
mod hex;
mod id;
mod id_gen;
mod json;
mod limits;
mod lock;
mod name;
mod queue;
mod redact;
mod retries;

#[cfg(any(test, feature = "fakes"))]
pub mod fakes;

pub use app::{
    App, AppId, AppKey, Approval, ApprovalId, Instance, InstanceId, Scope, ScopeKind, find_app,
    without_directory,
};
pub use backoff::backoff;
pub use causes::{causes, describe};
pub use clock::{Clock, Timestamp};
pub use color::Srgb8;
pub use error::{Classify, CoreError, ErrorCode, IdRejection};
pub use hex::hex;
pub use id::{Id, IdKind};
pub use id_gen::IdGen;
pub use json::json_length;
pub use limits::Limit;
pub use lock::lock;
pub use name::{is_given_name, is_lowercase_name};
pub use queue::{BoundedQueue, Overflow};
pub use redact::{Clean, REDACTED, names_secret, redact};
pub use retries::Retries;
