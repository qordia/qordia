//! Starts the runtime again after it crashed, or its event loop hung, on Windows (ADR 0017). A
//! process of its own watches it, which is this binary run again. Over the pipe that is that process's
//! standard input, the runtime tells it every few seconds that its event loop runs, and at last that
//! it leaves.

use core::fmt::Write as _;
use core::time::Duration;
use std::io::{self, Read, Write};
use std::os::windows::process::CommandExt;
use std::process::{ChildStdin, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Instant;

use qordia_audit::RuntimeFailure;
use qordia_core::{Clock, Limit, Retries, Timestamp};
use winsafe::co;
use winsafe::guard::CloseHandleGuard;
use winsafe::{HPROCESS, HPROCESSLIST};

/// Names the process to watch, for the one that watches it.
const WATCHES: &str = "QORDIA_WATCHES";
/// Tells the runtime that it was started again: after what, and when it was before.
const RESTARTED: &str = "QORDIA_RESTARTED";

/// How often the runtime says that its event loop runs, and the watcher looks whether it did.
pub const BEAT: Duration = Duration::from_secs(5);
/// How many looks in a row without a word from it are a hang: a minute. In looks, as there are none
/// while the computer sleeps.
const SILENT: u32 = 12;
/// How long Windows has to end a runtime that hangs.
const ENDING: u32 = 30_000;
/// How long what the runtime said last has to be heard, once it has ended.
const LAST_WORD: Duration = Duration::from_secs(1);
/// How long WebView2's browser process has to end after the runtime that started it, as the next
/// runtime cannot open the desk's folder before.
const BROWSER_ENDS: Duration = Duration::from_secs(10);
/// The most processes looked at for that.
const MOST_PROCESSES: usize = 100_000;

/// The exit code of a Rust panic.
const PANIC: u32 = 101;
/// The first of the exit codes with which Windows ends a program for what it did.
const FATAL: u32 = 0xC000_0000;
/// The one of those that is no fault: Ctrl and C in a console.
const CONTROL_C: u32 = 0xC000_013A;
/// What another program ends a process with, as `Stop-Process` and `Process.Kill` do.
const KILLED: u32 = u32::MAX;

/// What the runtime says: that its event loop runs, and that it ends in order from here on.
const RUNS: u8 = 0;
const LEAVES: u8 = 1;

/// The process that watches this one.
pub struct Watched(ChildStdin);

impl Watched {
    /// Says that the event loop runs. `false` once nothing watches.
    #[must_use]
    pub fn beat(&self) -> bool {
        (&self.0).write_all(&[RUNS]).is_ok()
    }

    /// Says that the desk ends, so however it does, it does not start again.
    pub fn leave(&self) {
        (&self.0).write_all(&[LEAVES]).ok();
    }
}

/// Has a process of its own watch this one, and start it again if it crashes or hangs: [`run_watcher`]
/// does. A hang counts from the first [`Watched::beat`] on. `None`, logged, if that process cannot
/// start.
#[must_use]
pub fn watch() -> Option<Watched> {
    let started = this_again().and_then(|mut watcher| {
        watcher
            .env(WATCHES, std::process::id().to_string())
            .stdin(Stdio::piped())
            .creation_flags(co::CREATE::NO_WINDOW.raw())
            .spawn()
    });
    let started = started
        .inspect_err(
            |error| tracing::warn!(%error, "the runtime does not start again if it crashes"),
        )
        .ok()?;
    started.stdin.map(Watched)
}

/// After what this process was started again, if it was.
#[must_use]
pub fn restarted() -> Option<RuntimeFailure> {
    Some(before()?.0)
}

/// In the process that [`watch`] starts, watches the runtime until it ends, and starts it again if it
/// has to, within the tries it has by `clock`. Called first, before the runtime does anything.
/// Elsewhere, `None`.
///
/// # Errors
///
/// What to tell the user, when the runtime stays down.
#[must_use]
pub fn run_watcher(clock: &dyn Clock) -> Option<Result<(), String>> {
    let watched: u32 = std::env::var(WATCHES).ok()?.parse().ok()?;
    let Some(runtime) = open(watched) else {
        return Some(Ok(()));
    };
    let failed = failure(&runtime);
    Some(failed.map_or(Ok(()), |failed| start_again(failed, watched, clock)))
}

/// The process `id`, unless it has ended.
fn open(id: u32) -> Option<CloseHandleGuard<HPROCESS>> {
    let access =
        co::PROCESS::SYNCHRONIZE | co::PROCESS::QUERY_LIMITED_INFORMATION | co::PROCESS::TERMINATE;
    HPROCESS::OpenProcess(access, false, id).ok()
}

/// Waits until `runtime` ends, or hangs and is ended. `None` if it ended in order, or someone ended
/// it, as from Task Manager.
fn failure(runtime: &HPROCESS) -> Option<RuntimeFailure> {
    let (heard, mut silence) = (hearing(), Silence::default());
    let look = u32::try_from(BEAT.as_millis()).ok();
    while runtime.WaitForSingleObject(look) == Ok(co::WAIT::TIMEOUT) {
        if heard.leaves.load(Ordering::Relaxed) {
            return None;
        }
        if silence.is_hang(heard.runs.swap(false, Ordering::Relaxed)) {
            return end(runtime).then_some(RuntimeFailure::Hung);
        }
    }
    if !is_crash(runtime.GetExitCodeProcess().ok()?) {
        return None;
    }
    // As it leaves, it may crash before its last word is heard.
    thread::sleep(LAST_WORD);
    let left = heard.leaves.load(Ordering::Relaxed);
    (!left).then_some(RuntimeFailure::Crashed)
}

/// What the runtime said, as a thread hears it.
#[derive(Default)]
struct Heard {
    /// Its event loop runs, since someone last looked.
    runs: AtomicBool,
    /// It ends in order.
    leaves: AtomicBool,
}

/// Ends `runtime`, which hangs. Whether it has ended.
fn end(runtime: &HPROCESS) -> bool {
    let ended = runtime.TerminateProcess(PANIC).is_ok();
    ended && runtime.WaitForSingleObject(Some(ENDING)) == Ok(co::WAIT::OBJECT_0)
}

/// Starts the thread that hears what the runtime says.
fn hearing() -> Arc<Heard> {
    let heard = Arc::new(Heard::default());
    let told = Arc::clone(&heard);
    thread::spawn(move || {
        let (mut words, mut word) = (std::io::stdin().lock(), [RUNS]);
        while words.read_exact(&mut word).is_ok() {
            let says = if word == [LEAVES] {
                &told.leaves
            } else {
                &told.runs
            };
            says.store(true, Ordering::Relaxed);
        }
    });
    heard
}

/// How many looks in a row found no word from the runtime, once there was a first.
#[derive(Default)]
struct Silence(Option<u32>);

impl Silence {
    /// Whether the runtime hangs, after one more look, at which it was `heard` or not.
    fn is_hang(&mut self, heard: bool) -> bool {
        self.0 = if heard {
            Some(0)
        } else {
            self.0.map(|looks| looks.saturating_add(1))
        };
        self.0.is_some_and(|looks| looks >= SILENT)
    }
}

/// Whether a process that ended with `code` crashed.
const fn is_crash(code: u32) -> bool {
    code == PANIC || (code >= FATAL && code != CONTROL_C && code != KILLED)
}

/// Waits, for at most [`BROWSER_ENDS`], until the WebView2 processes that the process `runtime`
/// started have ended.
fn browser_ended(runtime: u32) {
    let deadline = Instant::now() + BROWSER_ENDS;
    let Ok(mut all) = HPROCESSLIST::CreateToolhelp32Snapshot(co::TH32CS::SNAPPROCESS, None) else {
        return;
    };
    let started: Vec<u32> = all
        .iter_processes()
        .take(MOST_PROCESSES)
        .filter_map(Result::ok)
        .filter(|it| it.th32ParentProcessID == runtime)
        .filter(|it| it.szExeFile().eq_ignore_ascii_case("msedgewebview2.exe"))
        .map(|it| it.th32ProcessID)
        .collect();
    for id in started {
        let left = deadline.saturating_duration_since(Instant::now());
        if let Ok(browser) = HPROCESS::OpenProcess(co::PROCESS::SYNCHRONIZE, false, id) {
            browser
                .WaitForSingleObject(u32::try_from(left.as_millis()).ok())
                .ok();
        }
    }
}

/// Starts the runtime again after `failure` of the process `runtime`, if it has tries left by
/// `clock`, with what it was started with.
fn start_again(failure: RuntimeFailure, runtime: u32, clock: &dyn Clock) -> Result<(), String> {
    let mut retries = before().map(|(_, retries)| retries).unwrap_or_default();
    let Some(wait) = retries.after_failure(clock.now()) else {
        return Err(
            "the desk stopped working several times, so it was not started again".to_owned(),
        );
    };
    let until = Instant::now() + wait;
    browser_ended(runtime);
    thread::sleep(until.saturating_duration_since(Instant::now()));
    let started = this_again().and_then(|mut runtime| {
        runtime
            .env_remove(WATCHES)
            .env(RESTARTED, told(failure, &retries))
            .stdin(Stdio::null())
            .spawn()
    });
    let failed = |error| format!("the desk stopped working, and cannot start again: {error}");
    started.map(drop).map_err(failed)
}

/// This program once more, with the arguments it has.
fn this_again() -> io::Result<Command> {
    let mut program = Command::new(std::env::current_exe()?);
    program.args(std::env::args_os().skip(1));
    Ok(program)
}

/// What [`RESTARTED`] says: the failure, then the tries, in milliseconds since 1970.
fn told(failure: RuntimeFailure, retries: &Retries) -> String {
    retries
        .tried()
        .iter()
        .fold(failure.name().to_owned(), |mut told, at| {
            write!(told, ",{}", at.as_millis()).ok();
            told
        })
}

/// What [`RESTARTED`] says, if this process was started again.
fn before() -> Option<(RuntimeFailure, Retries)> {
    heard_of(&std::env::var(RESTARTED).ok()?)
}

/// The failure and the tries that `told` names.
fn heard_of(told: &str) -> Option<(RuntimeFailure, Retries)> {
    let mut parts = told.split(',');
    let name = parts.next()?;
    let failure = RuntimeFailure::ALL
        .into_iter()
        .find(|it| it.name() == name)?;
    let tries = parts
        .take(Limit::Retries.max())
        .filter_map(|at| at.parse().ok());
    Some((failure, tries.map(Timestamp::from_millis).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_minute_without_a_word_is_a_hang_but_not_before_the_first() {
        let mut silence = Silence::default();
        assert!((0..100).all(|_| !silence.is_hang(false)), "it still starts");
        assert!(!silence.is_hang(true));
        assert!((1..SILENT).all(|_| !silence.is_hang(false)));
        assert!(!silence.is_hang(true), "it spoke just in time");
        assert!((1..SILENT).all(|_| !silence.is_hang(false)));
        assert!(silence.is_hang(false));
        assert_eq!(BEAT * SILENT, Duration::from_mins(1));
    }

    #[test]
    fn only_what_a_crash_ends_with_is_a_crash() {
        // Reading memory that is not its own, a stack overflow, and `abort`.
        for code in [0xC000_0005, 0xC000_00FD, 0xC000_0409, 101] {
            assert!(is_crash(code), "{code:#x}");
        }
        // In order, a failure it told of or Task Manager, as Windows shuts down, Ctrl and C, and
        // `Stop-Process`.
        for code in [0, 1, 0x4001_0004, 0xC000_013A, 0xFFFF_FFFF] {
            assert!(!is_crash(code), "{code:#x}");
        }
    }

    #[test]
    fn a_runtime_started_again_knows_why_and_its_tries_count_on() {
        let start = Timestamp::from_millis(1_765_000_000_000);
        let mut retries = Retries::default();
        while let Some(wait) = retries.after_failure(start) {
            let told = told(RuntimeFailure::Hung, &retries);
            let (why, counted) = heard_of(&told).unwrap();
            assert_eq!(
                (why, &counted),
                (RuntimeFailure::Hung, &retries),
                "{wait:?}"
            );
        }
        assert_eq!(
            heard_of("crashed"),
            Some((RuntimeFailure::Crashed, Retries::default()))
        );
        assert_eq!(heard_of("fell,1"), None);
    }

    #[test]
    fn a_process_failed_if_it_crashed() {
        let ends = |code: &str| {
            let script = format!("ping -n 2 127.0.0.1 >nul & exit {code}");
            let mut child = Command::new("cmd").args(["/c", &script]).spawn().unwrap();
            let failed = failure(&open(child.id()).unwrap());
            child.wait().unwrap();
            failed
        };
        assert_eq!(ends("1"), None);
        // Reading memory that is not its own.
        assert_eq!(ends("-1073741819"), Some(RuntimeFailure::Crashed));
    }
}
