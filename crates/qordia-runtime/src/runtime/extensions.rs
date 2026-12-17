//! Extensions: the programs the runtime starts for the desk's user, which join the desk over its
//! local bridge. Each starts while the desk is the user's to use, runs until they sign out or lose
//! it, and is stopped then, which spends none of its tries. One that fails, by ending, by not
//! joining within [`JOIN_WITHIN`], or by running on for [`GRACE`] after its connection ended,
//! starts again as often as [`Retries`] allows, then stays stopped until the desk starts again.

use core::time::Duration;
use std::collections::BTreeMap;

use qordia_audit::Event as Audited;
use qordia_core::{AppId, InstanceId, Retries, Timestamp, lock};
use qordia_modules::{Loaded, Module};
use qordia_workspace::UserKey;
use url::Url;

use super::Runtime;
use crate::processes::{Ended, Processes};
#[cfg(not(target_arch = "wasm32"))]
use crate::programs::program_of;

/// How long a program has to join the desk once it started.
const JOIN_WITHIN: Duration = Duration::from_secs(15);
const NOT_JOINED: &str = "it did not join the desk within 15 seconds";
const _: () = assert!(JOIN_WITHIN.as_secs() == 15, "as NOT_JOINED says");
/// How long a program may run on once its connection to the desk ended.
const GRACE: Duration = Duration::from_secs(5);

/// Where one extension's program is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Run {
    /// Not running. It starts once it is wanted.
    #[default]
    Idle,
    /// It failed, and starts again then.
    Due(Timestamp),
    /// Started then, and not on the desk yet.
    Starting { pid: u32, since: Timestamp },
    /// On the desk as `instance`.
    Joined { pid: u32, instance: InstanceId },
    /// Its connection to the desk ended then.
    Left { pid: u32, since: Timestamp },
    /// Ended by the desk, which no longer wants it.
    Stopping { pid: u32 },
    /// Ended by the desk, because it failed as `why` says.
    Ending { pid: u32, why: &'static str },
    /// It failed too often.
    GaveUp,
}

impl Run {
    const fn pid(&self) -> Option<u32> {
        match *self {
            Self::Starting { pid, .. }
            | Self::Joined { pid, .. }
            | Self::Left { pid, .. }
            | Self::Stopping { pid }
            | Self::Ending { pid, .. } => Some(pid),
            Self::Idle | Self::Due(_) | Self::GaveUp => None,
        }
    }
}

#[derive(Debug, Default)]
struct Supervised {
    retries: Retries,
    run: Run,
}

/// An extension that failed, as `reason` says: it starts again, unless it is `stopped`.
struct Failed {
    id: AppId,
    reason: String,
    stopped: bool,
}

/// The extensions that have run, and whether they may join the desk. Held across the calls to
/// the processes port, which neither block nor call back, and with no other lock of the runtime.
#[derive(Debug, Default)]
pub(super) struct Extensions {
    by_id: BTreeMap<AppId, Supervised>,
    /// The user their programs run for.
    user: Option<UserKey>,
}

/// The extensions that run for `user`, and whether they may start now.
struct Wanted<'a> {
    kept: Vec<&'a Loaded>,
    starts: bool,
    user: Option<UserKey>,
}

impl Extensions {
    /// Takes in that the process `ended` ended at `now`: it failed, unless the desk stopped it
    /// because it was no longer wanted.
    fn ended(&mut self, ended: Ended, now: Timestamp, failed: &mut Vec<Failed>) {
        let mut each = self.by_id.iter_mut();
        let Some((id, supervised)) = each.find(|(_, s)| s.run.pid() == Some(ended.pid)) else {
            return;
        };
        let reason = match (&supervised.run, ended.code) {
            (Run::Stopping { .. }, _) => {
                supervised.run = Run::Idle;
                return;
            }
            (Run::Ending { why, .. }, _) => (*why).to_owned(),
            (_, Some(code)) => format!("it ended with exit code {code}"),
            (_, None) => "it was ended from outside the desk".to_owned(),
        };
        fail(id, supervised, now, reason, failed);
    }

    /// Stops the programs of the extensions not `kept`, and forgets when the others were due.
    fn stop_unwanted(&mut self, kept: &[&Loaded], processes: &dyn Processes) {
        let unwanted = (self.by_id.iter_mut())
            .filter(|(id, _)| !kept.iter().any(|l| l.module.id.app_id() == *id));
        for (_, supervised) in unwanted {
            match supervised.run {
                Run::Due(_) => supervised.run = Run::Idle,
                Run::Starting { pid, .. } | Run::Joined { pid, .. } | Run::Left { pid, .. } => {
                    supervised.run = Run::Stopping { pid };
                    processes.stop(pid);
                }
                Run::Ending { pid, .. } => supervised.run = Run::Stopping { pid },
                Run::Idle | Run::Stopping { .. } | Run::GaveUp => {}
            }
        }
    }

    /// Ends the programs that have not joined the desk in time, or that run on without it.
    fn end_stuck(&mut self, now: Timestamp, processes: &dyn Processes) {
        for supervised in self.by_id.values_mut() {
            let (pid, why) = match supervised.run {
                Run::Starting { pid, since } if now.saturating_since(since) >= JOIN_WITHIN => {
                    (pid, NOT_JOINED)
                }
                Run::Left { pid, since } if now.saturating_since(since) >= GRACE => {
                    (pid, "it ran on after its connection to the desk ended")
                }
                _ => continue,
            };
            supervised.run = Run::Ending { pid, why };
            processes.stop(pid);
        }
    }

    /// Starts the program of `extension`, of the desk whose manifest is at `desk`, with
    /// `processes`, if it is due at `now`.
    fn start(
        &mut self,
        (extension, desk): (&Module, &Url),
        now: Timestamp,
        processes: &dyn Processes,
        failed: &mut Vec<Failed>,
    ) {
        let id = extension.id.app_id();
        if !self.by_id.contains_key(id) {
            self.by_id.insert(id.clone(), Supervised::default());
        }
        let Some(supervised) = self.by_id.get_mut(id) else {
            return;
        };
        match supervised.run {
            Run::Idle => {}
            Run::Due(at) if at <= now => {}
            _ => return,
        }
        let started = program_of(extension, desk).and_then(|program| processes.start(id, &program));
        match started {
            Ok(pid) => supervised.run = Run::Starting { pid, since: now },
            Err(why) => {
                let reason = format!("it could not start: {why}");
                fail(id, supervised, now, reason, failed);
            }
        }
    }

    /// Whether the program of `id` that the desk started for `user` may join it now as `instance`,
    /// which it may once.
    fn join(&mut self, id: &AppId, instance: &InstanceId, user: &UserKey) -> bool {
        if self.user.as_ref() != Some(user) {
            return false;
        }
        let Some(supervised) = self.by_id.get_mut(id) else {
            return false;
        };
        let Run::Starting { pid, .. } = supervised.run else {
            return false;
        };
        let instance = instance.clone();
        supervised.run = Run::Joined { pid, instance };
        true
    }

    /// Takes in that the program of `id` on the desk as `instance` left it at `now`.
    fn left(&mut self, id: &AppId, instance: &InstanceId, now: Timestamp) {
        let Some(supervised) = self.by_id.get_mut(id) else {
            return;
        };
        if let Run::Joined { pid, instance: on } = &supervised.run
            && on == instance
        {
            supervised.run = Run::Left {
                pid: *pid,
                since: now,
            };
        }
    }
}

/// Has `supervised`, the extension `id`, start again after it failed at `now` as `reason` says,
/// unless it failed too often.
fn fail(
    id: &AppId,
    supervised: &mut Supervised,
    now: Timestamp,
    reason: String,
    failed: &mut Vec<Failed>,
) {
    let wait = supervised.retries.after_failure(now);
    supervised.run = wait.map_or(Run::GaveUp, |wait| Run::Due(now.saturating_add(wait)));
    let (id, stopped) = (id.clone(), wait.is_none());
    failed.push(Failed {
        id,
        reason,
        stopped,
    });
}

/// In WebAssembly, where the runtime has no processes port, no extension runs.
#[cfg(target_arch = "wasm32")]
fn program_of(_: &Module, _: &Url) -> Result<crate::processes::Program, String> {
    Err("extensions run only in the runtime on the desktop".to_owned())
}

impl Runtime {
    /// Lets time pass for the extensions: takes in which programs ended, stops those no longer
    /// wanted or stuck, and starts those due.
    pub(super) fn extensions_tick(&self) {
        let Some(processes) = self.ports.processes.as_deref() else {
            return;
        };
        let mut all = self.all_modules.modules().iter();
        if !all.any(|l| l.module.process().is_some()) {
            return;
        }
        let (now, desk) = (self.ports.clock.now(), self.manifest.location());
        let wanted = self.wanted_extensions(processes.ready());
        let mut failed = Vec::new();
        {
            let mut extensions = lock(&self.extensions);
            // The programs of another user end before this one's start.
            if extensions.user != wanted.user {
                extensions.stop_unwanted(&[], processes);
                extensions.user = wanted.user;
            }
            for ended in processes.ended() {
                extensions.ended(ended, now, &mut failed);
            }
            extensions.stop_unwanted(&wanted.kept, processes);
            extensions.end_stuck(now, processes);
            let due = if wanted.starts {
                wanted.kept.as_slice()
            } else {
                &[]
            };
            for extension in due {
                let program = (&extension.module, desk);
                extensions.start(program, now, processes, &mut failed);
            }
        }
        for failure in &failed {
            self.extension_failed(failure);
        }
    }

    /// The extensions the user has, which run while the desk's bridge is `open` until the user
    /// signs out, and whether they may start now, while the desk is the user's to use.
    fn wanted_extensions(&self, open: bool) -> Wanted<'_> {
        let user = self.owner();
        if !open || user.is_none() {
            let (kept, starts) = (Vec::new(), false);
            return Wanted { kept, starts, user };
        }
        let admitted = self.admitted();
        let modules = self.all_modules.modules().iter();
        let kept = modules
            .filter(|l| l.module.process().is_some() && admitted.has_module(l))
            .collect();
        let starts = self.viewer().is_ok();
        Wanted { kept, starts, user }
    }

    /// Whether the program of the extension `id` may join the desk as `instance` for `user`: the
    /// desk started it for them, and it has not joined yet.
    pub(super) fn extension_joins(
        &self,
        id: &AppId,
        instance: &InstanceId,
        user: &UserKey,
    ) -> bool {
        lock(&self.extensions).join(id, instance, user)
    }

    /// The program of the extension `id` on the desk as `instance` left it.
    pub(super) fn extension_left(&self, id: &AppId, instance: &InstanceId) {
        let now = self.ports.clock.now();
        lock(&self.extensions).left(id, instance, now);
    }

    fn extension_failed(&self, failed: &Failed) {
        let (id, reason) = (failed.id.as_str(), failed.reason.as_str());
        tracing::warn!(module = id, reason, "an extension failed");
        let audit = &self.ports.audit;
        audit.record(&Audited::ExtensionFailed { id, reason });
        if failed.stopped {
            tracing::error!(
                module = id,
                "an extension failed too often, and stays stopped"
            );
            audit.record(&Audited::ExtensionStopped(id));
        }
    }
}
