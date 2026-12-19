//! The programs of the desk's extensions (the runtime's `Processes` port): each started in its
//! folder with the bridge's URL and a secret that joins it to the desk once, and ended as the
//! runtime asks or the bridge closes.

use std::collections::BTreeMap;
use std::io;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use qordia_auth::{Entropy, random_secret};
use qordia_core::{AppId, Limit, lock};
use qordia_runtime::{Ended, Processes, Program};

use crate::secrets::{Hash, hash};

/// The variable that tells a program where the bridge is.
const URL: &str = "QORDIA_BRIDGE_URL";
/// The variable that gives a program its secret.
const SECRET: &str = "QORDIA_BRIDGE_SECRET";

/// Starts and ends the programs of the desk's extensions, once its bridge is open.
pub struct Launcher {
    /// Where the bridge's secrets come from.
    pub(crate) entropy: Arc<dyn Entropy>,
    running: Mutex<Running>,
}

#[derive(Default)]
struct Running {
    /// Where the bridge is, while it is open.
    url: Option<String>,
    /// Each program by its process, with the hash of the secret it was given.
    children: BTreeMap<u32, (Child, Hash)>,
    /// The secrets that have yet to join, with the extension of each.
    secrets: BTreeMap<Hash, AppId>,
}

impl Launcher {
    /// A launcher whose secrets, and those of the bridge, come from `entropy`.
    #[must_use]
    pub fn new(entropy: Arc<dyn Entropy>) -> Self {
        Self {
            entropy,
            running: Mutex::default(),
        }
    }

    /// Lets it start programs, which join the bridge at `url`.
    pub(crate) fn opened(&self, url: &str) {
        lock(&self.running).url = Some(url.to_owned());
    }

    /// The extension whose program holds `secret`, which it may join the desk with.
    pub(crate) fn holder(&self, secret: &str) -> Option<AppId> {
        lock(&self.running).secrets.get(&hash(secret)).cloned()
    }

    /// The program that holds `secret` joined the desk, and cannot join with it again.
    pub(crate) fn joined(&self, secret: &str) {
        lock(&self.running).secrets.remove(&hash(secret));
    }

    /// Ends every program it started, without waiting for them, and starts no more.
    pub(crate) fn closed(&self) {
        let mut running = lock(&self.running);
        running.url = None;
        running.secrets.clear();
        for (pid, (mut child, _)) in std::mem::take(&mut running.children) {
            kill(pid, &mut child);
        }
    }
}

impl Processes for Launcher {
    fn start(&self, extension: &AppId, program: &Program) -> Result<u32, String> {
        let mut running = lock(&self.running);
        let url = running.url.clone().ok_or("the desk's bridge is not open")?;
        if running.children.len() >= Limit::Modules.max() {
            return Err("the desk runs as many programs as it may".to_owned());
        }
        let secret = random_secret(&*self.entropy).map_err(|error| error.to_string())?;
        let child = command(program, &url, &secret)
            .spawn()
            .map_err(|error| spawn_failed(program, &error))?;
        let (pid, hash) = (child.id(), hash(&secret));
        running.children.insert(pid, (child, hash));
        running.secrets.insert(hash, extension.clone());
        Ok(pid)
    }

    fn ready(&self) -> bool {
        lock(&self.running).url.is_some()
    }

    fn stop(&self, pid: u32) {
        if let Some((child, _)) = lock(&self.running).children.get_mut(&pid) {
            kill(pid, child);
        }
    }

    fn ended(&self) -> Vec<Ended> {
        let mut running = lock(&self.running);
        let Running {
            children, secrets, ..
        } = &mut *running;
        let mut ended = Vec::new();
        children.retain(|&pid, (child, hash)| match child.try_wait() {
            Ok(None) => true,
            Ok(Some(status)) => {
                secrets.remove(hash);
                let code = status.code();
                ended.push(Ended { pid, code });
                false
            }
            Err(error) => {
                tracing::warn!(%error, pid, "the desk cannot tell if a program runs");
                true
            }
        });
        ended
    }
}

/// How `program` starts in its folder, with nothing to read, and with the bridge at `url` and
/// `secret` in its environment.
fn command(program: &Program, url: &str, secret: &str) -> Command {
    let file = program.file();
    let mut command = match program {
        Program::Binary(_) => Command::new(file),
        Program::Node(_) => {
            let mut node = Command::new("node");
            node.arg(file);
            node
        }
    };
    if let Some(folder) = file.parent() {
        command.current_dir(folder);
    }
    command.env(URL, url).env(SECRET, secret);
    command.stdin(Stdio::null());
    no_window(&mut command);
    command
}

/// On Windows, a program that has a console starts without a window of its own.
#[cfg(windows)]
fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_window(_: &mut Command) {}

fn spawn_failed(program: &Program, error: &io::Error) -> String {
    if matches!(program, Program::Node(_)) && error.kind() == io::ErrorKind::NotFound {
        return "Node.js, which runs it, is not on the PATH".to_owned();
    }
    let file = program.file();
    let name = file.file_name().unwrap_or(file.as_os_str());
    format!("{}: {error}", name.to_string_lossy())
}

fn kill(pid: u32, child: &mut Child) {
    if let Err(error) = child.kill() {
        tracing::debug!(%error, pid, "a program had ended before the desk ended it");
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;
    use std::path::{Path, PathBuf};

    use qordia_auth::fakes::FakeEntropy;
    use serde_json::Value;

    use super::*;

    /// A program that writes what the desk told it to `told.json` in its folder, then runs on.
    const TELLS: &str = "require('node:fs').writeFileSync('told.json', JSON.stringify({ \
        url: process.env.QORDIA_BRIDGE_URL, secret: process.env.QORDIA_BRIDGE_SECRET })); \
        setInterval(() => {}, 1000);";

    fn told(folder: &Path) -> Value {
        let file = folder.join("told.json");
        // The program may be writing it still: wait until it is whole.
        for _ in 0..200 {
            let text = std::fs::read(&file).ok();
            if let Some(told) = text.and_then(|text| serde_json::from_slice(&text).ok()) {
                return told;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("the program said nothing");
    }

    /// Starts the program in a folder of its own, and what it was told.
    fn started(launcher: &Launcher, extension: &AppId) -> (u32, Value, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        let script = folder.path().join("main.cjs");
        std::fs::write(&script, TELLS).unwrap();
        let pid = launcher.start(extension, &Program::Node(script)).unwrap();
        (pid, told(folder.path()), folder)
    }

    fn ended(launcher: &Launcher, pid: u32) -> Ended {
        for _ in 0..200 {
            if let Some(gone) = launcher.ended().into_iter().find(|gone| gone.pid == pid) {
                return gone;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("it runs on");
    }

    #[test]
    fn a_program_joins_with_its_secret_once_and_not_once_it_ended() {
        let launcher = Launcher::new(Arc::new(FakeEntropy::default()));
        let pricer = AppId::parse("acme.pricer").unwrap();
        let script = Program::Node(PathBuf::from("main.cjs"));
        let closed = launcher.start(&pricer, &script).unwrap_err();
        assert_eq!(closed, "the desk's bridge is not open");
        launcher.opened("ws://127.0.0.1:4100");

        let (_, told_first, _a) = started(&launcher, &pricer);
        assert_eq!(told_first["url"], "ws://127.0.0.1:4100");
        let secret = told_first["secret"].as_str().unwrap();
        assert_eq!(launcher.holder(secret), Some(pricer.clone()));
        assert_eq!(
            launcher.holder(secret),
            Some(pricer.clone()),
            "till it joins"
        );
        launcher.joined(secret);
        assert_eq!(launcher.holder(secret), None, "once");

        let (second, told_second, _b) = started(&launcher, &pricer);
        assert_ne!(told_second["secret"], told_first["secret"]);
        launcher.stop(second);
        assert_eq!(ended(&launcher, second).pid, second);
        let secret = told_second["secret"].as_str().unwrap();
        assert_eq!(launcher.holder(secret), None, "it ended unjoined");

        launcher.closed();
        assert_eq!(launcher.ended(), [], "the bridge closed with them");
        let after = launcher.start(&pricer, &script).unwrap_err();
        assert_eq!(after, "the desk's bridge is not open");
    }
}
