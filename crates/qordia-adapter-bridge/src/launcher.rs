//! The runtime's `Processes` port. The program of each of the desk's extensions starts in its folder
//! with the bridge's URL and a secret that joins it to the desk once, and ends as the runtime asks or
//! the bridge closes. Those of native apps are `native.rs`'s. Each that speaks FDC3 gets the same, with
//! a secret that joins it as its instance for as long as it runs.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use qordia_auth::{Entropy, random_secret};
use qordia_core::{AppId, InstanceId, Limit, lock};
use qordia_manifest::Native;
use qordia_policy::NativeRules;
use qordia_runtime::{Became, Ended, News, Processes, Program};
use url::Url;

use crate::native::Natives;
use crate::secrets::{Hash, Holder, hash};

/// The variable that tells a program where the bridge is.
const URL: &str = "QORDIA_BRIDGE_URL";
/// The variable that gives a program its secret.
const SECRET: &str = "QORDIA_BRIDGE_SECRET";
/// The variable that tells a program which app it is.
const APP: &str = "QORDIA_APP_ID";

/// What a program that the desk starts joins it with.
pub(crate) struct Pass {
    url: String,
    secret: String,
    /// The native app that it is.
    app: Option<AppId>,
}

/// The variables that give a program its `pass`. It has none of the others, not even those that this
/// process was started with.
pub(crate) fn variables(pass: Option<&Pass>) -> [(&'static str, Option<&str>); 3] {
    let app = pass.and_then(|it| it.app.as_ref());
    [
        (URL, pass.map(|it| &*it.url)),
        (SECRET, pass.map(|it| &*it.secret)),
        (APP, app.map(AppId::as_str)),
    ]
}

/// Starts and ends the programs of the desk's extensions, once its bridge is open, and those of its
/// native apps.
pub struct Launcher {
    /// Where the bridge's secrets come from.
    pub(crate) entropy: Arc<dyn Entropy>,
    running: Mutex<Running>,
    natives: Natives,
}

/// The programs of extensions, and what any program that the desk started joins it with.
#[derive(Default)]
struct Running {
    /// Where the bridge is, while it is open.
    url: Option<String>,
    /// Each program by its process, with the hash of the secret it was given.
    children: BTreeMap<u32, (Child, Hash)>,
    /// The secrets that programs may join with, and what each then is: an extension's until it has
    /// joined, and that of a native app while its program runs.
    secrets: BTreeMap<Hash, Holder>,
}

impl Running {
    /// What a program joins the desk with, as the native app `app` if it is one.
    fn pass(&self, entropy: &dyn Entropy, app: Option<&AppId>) -> Result<Pass, String> {
        let url = self.url.clone().ok_or("the desk's bridge is not open")?;
        let secret = random_secret(entropy).map_err(|error| error.to_string())?;
        let app = app.cloned();
        Ok(Pass { url, secret, app })
    }
}

impl Launcher {
    /// The launcher of the desk whose manifest is at `desk`, whose native apps start as `rules` let them.
    /// Its secrets, and those of the bridge, come from `entropy`.
    #[must_use]
    pub fn new(entropy: Arc<dyn Entropy>, rules: NativeRules, desk: &Url) -> Self {
        Self {
            entropy,
            running: Mutex::default(),
            natives: Natives::new(rules, desk),
        }
    }

    /// Lets it start programs, which join the bridge at `url`.
    pub(crate) fn opened(&self, url: &str) {
        lock(&self.running).url = Some(url.to_owned());
    }

    /// The extension, or the native app's instance, whose program holds `secret`, which it may join the
    /// desk with.
    pub(crate) fn holder(&self, secret: &str) -> Option<Holder> {
        lock(&self.running).secrets.get(&hash(secret)).cloned()
    }

    /// The program that holds `secret` joined the desk. An extension's cannot join with it again.
    pub(crate) fn joined(&self, secret: &str) {
        let joined = hash(secret);
        let stays = |hash: &Hash, holder: &Holder| *hash != joined || holder.instance.is_some();
        let mut running = lock(&self.running);
        running.secrets.retain(|hash, holder| stays(hash, holder));
    }

    /// What the program of `instance`, of the native app `app`, joins the desk with.
    fn pass(&self, instance: &InstanceId, app: &AppId) -> Result<Pass, String> {
        let mut running = lock(&self.running);
        let pass = running.pass(&*self.entropy, Some(app))?;
        let holder = Holder {
            app: app.clone(),
            instance: Some(instance.clone()),
        };
        running.secrets.insert(hash(&pass.secret), holder);
        Ok(pass)
    }

    /// Ends every program of an extension, without waiting for them, and starts no more.
    pub(crate) fn closed(&self) {
        let mut running = lock(&self.running);
        running.url = None;
        running.secrets.clear();
        for (pid, (mut child, _)) in std::mem::take(&mut running.children) {
            kill(pid, &mut child);
        }
    }

    /// The programs of extensions that ended since the last call.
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

impl Processes for Launcher {
    fn start(&self, extension: &AppId, program: &Program) -> Result<u32, String> {
        let mut running = lock(&self.running);
        let pass = running.pass(&*self.entropy, None)?;
        if running.children.len() >= Limit::Modules.max() {
            return Err("the desk runs as many programs as it may".to_owned());
        }
        let child = command(program, &pass)
            .spawn()
            .map_err(|error| spawn_failed(program, &error))?;
        let (pid, hash) = (child.id(), hash(&pass.secret));
        running.children.insert(pid, (child, hash));
        let holder = Holder {
            app: extension.clone(),
            instance: None,
        };
        running.secrets.insert(hash, holder);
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

    fn check(&self, app: &AppId, native: &Native) {
        self.natives.check(app, native);
    }

    fn begin(&self, instance: &InstanceId, app: &AppId, native: &Native) {
        let pass = native.speaks_fdc3().then(|| self.pass(instance, app));
        let pass = pass.transpose().unwrap_or_else(|why| {
            tracing::warn!(why, %app, "a native app starts with no way to join the desk");
            None
        });
        self.natives.begin(instance, native, pass);
    }

    fn runs(&self, instance: &InstanceId) -> bool {
        self.natives.runs(instance)
    }

    fn front(&self, instance: &InstanceId) {
        self.natives.front(instance);
    }

    fn ask_to_close(&self, instance: &InstanceId, anew: bool) {
        self.natives.ask_to_close(instance, anew);
    }

    fn end(&self, instance: &InstanceId) {
        self.natives.end(instance);
    }

    fn news(&self) -> Vec<News> {
        let mut news = self.natives.news();
        let over = news.iter().filter_map(|it| match it {
            News::Native(instance, Became::Refused(_) | Became::Ended) => Some(instance),
            _ => None,
        });
        let over: BTreeSet<_> = over.collect();
        let is_over = |it: &Holder| it.instance.as_ref().is_some_and(|it| over.contains(it));
        let mut running = lock(&self.running);
        running.secrets.retain(|_, holder| !is_over(holder));
        drop(running);
        news.extend(self.ended().into_iter().map(News::Extension));
        news
    }
}

/// How `program` starts in its folder, with nothing to read, and with `pass` in its environment.
fn command(program: &Program, pass: &Pass) -> Command {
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
    for (name, value) in variables(Some(pass)) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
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
    use qordia_policy::{Policies, Read};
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
        let rules = Policies::parse(&Read::default()).unwrap().native_apps(true);
        let desk = Url::parse("file:///C:/desk/qordia.json").unwrap();
        let launcher = Launcher::new(Arc::new(FakeEntropy::default()), rules, &desk);
        let pricer = AppId::parse("acme.pricer").unwrap();
        let script = Program::Node(PathBuf::from("main.cjs"));
        let closed = launcher.start(&pricer, &script).unwrap_err();
        assert_eq!(closed, "the desk's bridge is not open");
        launcher.opened("ws://127.0.0.1:4100");

        let (_, told_first, _a) = started(&launcher, &pricer);
        assert_eq!(told_first["url"], "ws://127.0.0.1:4100");
        let secret = told_first["secret"].as_str().unwrap();
        let holder = Some(Holder {
            app: pricer.clone(),
            instance: None,
        });
        assert_eq!(launcher.holder(secret), holder);
        assert_eq!(launcher.holder(secret), holder, "till it joins");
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
