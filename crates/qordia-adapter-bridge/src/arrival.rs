//! How a program came to the bridge, for the desk to tell its user which one it is.

use std::net::SocketAddr;
use std::time::SystemTime;

use tokio::net::TcpStream;

/// How a program came to the bridge.
pub(crate) struct Arrival {
    /// The ends of its connection: its own and the bridge's.
    #[cfg_attr(not(windows), expect(dead_code, reason = "only Windows looks it up"))]
    ends: Option<(SocketAddr, SocketAddr)>,
    #[cfg_attr(not(windows), expect(dead_code, reason = "only Windows looks it up"))]
    at: SystemTime,
    /// Whether it joins as an agent.
    pub(crate) as_agent: bool,
}

impl Arrival {
    /// Over `stream`, now.
    pub(crate) fn of(stream: &TcpStream) -> Self {
        Self {
            ends: stream.peer_addr().ok().zip(stream.local_addr().ok()),
            at: SystemTime::now(),
            as_agent: false,
        }
    }

    /// The path of the program's executable, then those of its parents, as far as the system says.
    #[cfg(windows)]
    pub(crate) fn chain(&self) -> Vec<String> {
        let Some((SocketAddr::V4(from), SocketAddr::V4(to))) = self.ends else {
            return Vec::new();
        };
        let since = self.at.duration_since(SystemTime::UNIX_EPOCH);
        match qordia_sys_windows::process_of(from, to) {
            Ok(Some(process)) => windows::chain(process, since.unwrap_or_default().as_secs()),
            Ok(None) => Vec::new(),
            Err(error) => {
                tracing::warn!(%error, "the bridge cannot tell which program an agent runs in");
                Vec::new()
            }
        }
    }

    /// Nothing, as the desk asks only Windows so far (ADR 0025).
    #[cfg(not(windows))]
    #[expect(clippy::unused_self, reason = "Windows looks up the connection")]
    pub(crate) const fn chain(&self) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(windows)]
mod windows {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    /// How many processes the desk looks at, from the one that connected to its parents.
    const GENERATIONS: usize = 9;

    /// The path of the executable of `process`, then those of its parents. It ran at `at`, in seconds
    /// since 1970. A parent that started after its child is another process that has the id by now.
    pub(super) fn chain(process: u32, at: u64) -> Vec<String> {
        let mut system = match System::new() {
            Ok(system) => system,
            Err(error) => {
                tracing::warn!(%error, "the bridge cannot read the computer's processes");
                return Vec::new();
            }
        };
        let kind = ProcessRefreshKind::nothing().with_exe(UpdateKind::Always);
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
        let (mut next, mut before) = (Some(Pid::from_u32(process)), at);
        let mut chain = Vec::new();
        for _ in 0..GENERATIONS {
            let Some(process) = next.and_then(|id| system.process(id)) else {
                break;
            };
            let started = process.start_time();
            let known = started > 0 && started <= before;
            let Some(path) = process.exe().filter(|_| known) else {
                break;
            };
            chain.push(path.to_string_lossy().into_owned());
            (next, before) = (process.parent(), started);
        }
        chain
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::time::UNIX_EPOCH;

    use super::*;

    #[test]
    fn the_chain_starts_at_this_program_and_goes_on_with_what_started_it() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let me = std::env::current_exe().unwrap();
        let chain = windows::chain(std::process::id(), now.as_secs());
        assert_eq!(chain.first().map(String::as_str), me.to_str());
        assert!(chain.len() > 1, "cargo started it: {chain:?}");
        let late = windows::chain(std::process::id(), 1);
        assert_eq!(late, Vec::<String>::new(), "it started after it connected");
    }
}
