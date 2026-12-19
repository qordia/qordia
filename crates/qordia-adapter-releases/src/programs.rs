//! The `Runs` port over the programs of the runtimes kept: each starts apart from the launcher, and
//! which versions run is read from this computer's processes.

use core::time::Duration;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};

use qordia_audit::Exit;
use qordia_releases::{Keeper, RuntimeStore};
use qordia_runtime::{Runs, Start};
use semver::Version;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::FolderStore;

/// How many times a wait looks whether the program ended.
const LOOKS: u32 = 10;

impl Runs for FolderStore {
    type Started = Child;

    fn start(&self, start: &Start, args: &[String]) -> Result<Child, String> {
        let program = self.program(&start.kept, &start.program);
        let mut command = Command::new(program.map_err(|error| error.to_string())?);
        command.args(args).stdin(Stdio::null());
        // Apart from the launcher's terminal, which may close before the desk does.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().map_err(|error| error.to_string())
    }

    fn ended(&self, started: &mut Child, wait: Duration) -> Option<Exit> {
        let step = wait / LOOKS;
        for _ in 0..LOOKS {
            match started.try_wait() {
                Ok(Some(status)) => return Some(exit_of(status)),
                Ok(None) => std::thread::sleep(step),
                Err(error) => {
                    tracing::warn!(%error, "cannot tell whether a runtime ended");
                    std::thread::sleep(wait);
                    return None;
                }
            }
        }
        None
    }

    /// The versions of the user's copies that a process runs a program of.
    fn running(&self) -> Option<Vec<Version>> {
        let kept = self.kept().ok()?;
        let users = kept.into_iter().filter(|kept| kept.keeper == Keeper::User);
        let copies = users.filter_map(|kept| {
            let folder = self.copy(&kept).ok()?.canonicalize().ok()?;
            Some((kept.version, folder))
        });
        let copies: Vec<(Version, PathBuf)> = copies.collect();
        if copies.is_empty() {
            return Some(Vec::new());
        }
        let programs = programs()?;
        let runs = |folder: &PathBuf| programs.iter().any(|program| program.starts_with(folder));
        let running = copies.into_iter().filter(|(_, folder)| runs(folder));
        Some(running.map(|(version, _)| version).collect())
    }
}

/// How a program that ended with `status` ended.
fn exit_of(status: ExitStatus) -> Exit {
    #[cfg(unix)]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        return Exit::Signal(signal);
    }
    Exit::Code(status.code().unwrap_or_default().cast_unsigned())
}

/// The program of each process of this computer that can be read, with links followed.
fn programs() -> Option<Vec<PathBuf>> {
    let mut system = System::new()
        .inspect_err(|error| tracing::warn!(%error, "cannot read the computer's processes"))
        .ok()?;
    let kind = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    let programs: BTreeSet<&Path> = system
        .processes()
        .values()
        .filter_map(|process| process.exe())
        .collect();
    Some(
        programs
            .into_iter()
            .filter_map(|exe| fs::canonicalize(exe).ok())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use qordia_releases::{Kept, Release, ReleaseFile};

    use super::*;

    const WAITS: &str = "programs::tests::stand_in_that_waits";
    const ABORTS: &str = "programs::tests::stand_in_that_aborts";

    /// Stands in for a runtime's program that runs, when the test below starts this binary so.
    #[test]
    #[ignore = "a stand-in the tests start"]
    fn stand_in_that_waits() {
        std::thread::sleep(Duration::from_mins(1));
    }

    /// Stands in for a runtime's program that crashes.
    #[test]
    #[ignore = "a stand-in the tests start"]
    fn stand_in_that_aborts() {
        std::process::abort();
    }

    /// Starts the stand-in `test` from the copy `start` names.
    fn stand_in(store: &FolderStore, start: &Start, test: &str) -> Child {
        let args = ["--exact", test, "--ignored", "--quiet"].map(str::to_owned);
        store.start(start, &args).unwrap()
    }

    /// How `started` ended, waiting for it a while.
    fn ended(store: &FolderStore, started: &mut Child) -> Exit {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(exit) = store.ended(started, Duration::from_millis(500)) {
                return exit;
            }
            assert!(Instant::now() < deadline, "it never ended");
        }
    }

    #[test]
    #[cfg_attr(miri, ignore = "starts processes")]
    fn a_program_kept_runs_and_is_told_how_it_ended() {
        let user = tempfile::tempdir().unwrap();
        let store = FolderStore::new(user.path().to_owned(), None);
        let program = format!("qordia{}", std::env::consts::EXE_SUFFIX);
        let this = fs::read(std::env::current_exe().unwrap()).unwrap();
        let file = ReleaseFile {
            path: program.clone(),
            bytes: this,
            executable: true,
        };
        let version = Version::new(1, 2, 0);
        let release = Release {
            version: version.clone(),
            statement: b"{}".to_vec(),
            signature: b"jws".to_vec(),
            files: vec![file],
        };
        store.keep(&release).unwrap();
        let kept = Kept {
            version: version.clone(),
            keeper: Keeper::User,
        };
        let start = Start { kept, program };

        let mut started = stand_in(&store, &start, WAITS);
        assert_eq!(store.ended(&mut started, Duration::ZERO), None);
        assert_eq!(store.running(), Some(vec![version]));
        started.kill().unwrap();
        assert!(
            !ended(&store, &mut started).is_crash(),
            "another program ended it"
        );
        assert_eq!(store.running(), Some(Vec::new()));

        let mut started = stand_in(&store, &start, ABORTS);
        let crashed = ended(&store, &mut started);
        assert!(crashed.is_crash(), "{crashed:?}");
    }
}
