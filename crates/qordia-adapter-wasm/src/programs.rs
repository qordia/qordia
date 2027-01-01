//! The programs of a test desk: apps of `type` `other` and native ones that speak FDC3, which join it over
//! a bridge in memory.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Arc;

use qordia_core::{AppId, InstanceId};
use qordia_permissions::Command;
use qordia_runtime::fakes::RecordingBridge;
use qordia_runtime::{Answer, Caller, Joining, Reply, Runtime, RuntimeError};
use serde_json::Value;

#[derive(Default)]
pub(crate) struct Programs {
    pub(crate) bridge: Arc<RecordingBridge>,
    joined: RefCell<BTreeSet<InstanceId>>,
}

impl Programs {
    /// A program joins the desk of `runtime` as `app`.
    pub(crate) fn join(&self, runtime: &Runtime, app: &AppId) -> Result<InstanceId, RuntimeError> {
        let joining = Joining {
            instance: None,
            as_agent: false,
            chain: &Vec::new,
        };
        let (instance, _) = runtime.bridge_join(app, joining, |_| {})?;
        self.joined.borrow_mut().insert(instance.clone());
        Ok(instance)
    }

    /// Whether `instance` is a program, and not a window's page.
    pub(crate) fn has(&self, instance: &InstanceId) -> bool {
        self.joined.borrow().contains(instance)
    }
}

/// Has `runtime` run `command` with `args` for `caller`. The two that carry messages and events run as
/// in a desk with a bridge: a program posts its messages there, and hears of none that the desktop
/// agent does not take, and a page watches events through a channel of its own.
pub(crate) fn call(
    runtime: &Runtime,
    caller: &Caller,
    command: Command,
    args: &Value,
    reply: Reply,
) {
    match (caller, command) {
        (Caller::Bridge(me), Command::Fdc3Post) => {
            let message = args["message"].as_str().unwrap_or_default();
            drop(runtime.bridge_post(me, message));
            reply(Ok(Answer::Passed));
        }
        (Caller::App(_) | Caller::Module(_), Command::WatchEvents) => reply(Ok(Answer::Passed)),
        _ => runtime.call(caller, command, args, reply),
    }
}
