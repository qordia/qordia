//! The programs of the desk's native apps. Each is found, checked and started on a thread of its own,
//! as reading who signed a program takes a while. Each runs on when the bridge closes or the desk ends.
//! Those that speak FDC3 join the bridge.

use std::collections::{BTreeMap, VecDeque};
use std::mem;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use qordia_core::{AppId, ErrorCode, InstanceId, Limit, lock};
use qordia_manifest::Native;
use qordia_policy::NativeRules;
use qordia_runtime::{Became, News, NotStarted};
use qordia_sys_windows::{Job, ask_to_close, bring_to_front, windows_of};
use url::Url;

use crate::launcher::Pass;
use crate::program::Programs;

/// What may take a while.
enum Ask {
    Check(AppId, Native),
    Begin(InstanceId, Native, Option<Pass>),
    Front(InstanceId),
}

/// A program that runs.
struct App {
    job: Job,
    /// Its windows that are still to be asked to close, once one was.
    left: Option<Vec<usize>>,
}

impl App {
    /// Whether every process of it has ended. Not while Windows does not say.
    fn has_ended(&self) -> bool {
        self.job.processes().is_ok_and(|it| it.is_empty())
    }
}

/// The programs that run, and what the runtime has yet to hear of them.
#[derive(Default)]
struct Running {
    apps: BTreeMap<InstanceId, App>,
    news: Vec<News>,
}

/// Starts the programs of the desk's native apps.
pub(crate) struct Natives {
    programs: Arc<Programs>,
    running: Arc<Mutex<Running>>,
    /// Where the thread takes what is asked, which starts at the first.
    asks: OnceLock<SyncSender<Ask>>,
}

impl Natives {
    /// Those of the desk whose manifest is at `desk`, as far as `rules` let them start.
    pub(crate) fn new(rules: NativeRules, desk: &Url) -> Self {
        Self {
            programs: Arc::new(Programs::new(rules, desk)),
            running: Arc::default(),
            asks: OnceLock::new(),
        }
    }

    /// Finds the program of `native` now, and gives where it is, if the desk may start it.
    pub(crate) fn find(&self, native: &Native) -> Result<String, NotStarted> {
        self.programs.find(native).map(|it| it.path().to_owned())
    }

    pub(crate) fn check(&self, app: &AppId, native: &Native) {
        if !self.ask(Ask::Check(app.clone(), native.clone())) {
            tracing::warn!(%app, "the desk cannot tell whether a native app can start");
        }
    }

    pub(crate) fn begin(&self, instance: &InstanceId, native: &Native, pass: Option<Pass>) {
        if !self.ask(Ask::Begin(instance.clone(), native.clone(), pass)) {
            let why = NotStarted {
                code: ErrorCode::Unavailable,
                reason: "the desk cannot start programs now".to_owned(),
                path: native.path.to_string(),
            };
            lock(&self.running).became(instance, Became::Refused(why));
        }
    }

    /// Whether `instance` runs, or has yet to start, as its program may do something before the desk has
    /// noted its job.
    pub(crate) fn runs(&self, instance: &InstanceId) -> bool {
        let running = lock(&self.running);
        !running.apps.get(instance).is_some_and(App::has_ended)
    }

    pub(crate) fn front(&self, instance: &InstanceId) {
        if !self.ask(Ask::Front(instance.clone())) {
            tracing::warn!(%instance, "a native app cannot come to the front now");
        }
    }

    pub(crate) fn ask_to_close(&self, instance: &InstanceId, anew: bool) {
        if let Some(app) = lock(&self.running).apps.get_mut(instance) {
            let left = app.left.take().filter(|_| !anew);
            let windows = windows_of(&processes(&app.job));
            app.left = ask_each(windows, left.as_deref(), ask_to_close);
        }
    }

    pub(crate) fn end(&self, instance: &InstanceId) {
        if let Some(app) = lock(&self.running).apps.get(instance)
            && let Err(error) = app.job.end()
        {
            tracing::warn!(%error, %instance, "a native app cannot be ended");
        }
    }

    /// What became of the programs since the last call.
    pub(crate) fn news(&self) -> Vec<News> {
        let mut running = lock(&self.running);
        let Running { apps, news } = &mut *running;
        let ended = apps.extract_if(.., |_, app| app.has_ended());
        news.extend(ended.map(|(instance, _)| News::Native(instance, Became::Ended)));
        mem::take(news)
    }

    /// Has the thread do as `asked`. False if it cannot, or has too much to do.
    fn ask(&self, asked: Ask) -> bool {
        let asks = self.asks.get_or_init(|| {
            let (asks, asked) = sync_channel(Limit::Apps.max());
            let (programs, running) = (Arc::clone(&self.programs), Arc::clone(&self.running));
            let thread = thread::Builder::new().name("qordia-native".to_owned());
            if let Err(error) = thread.spawn(move || answer(&asked, &programs, &running)) {
                tracing::error!(%error, "native apps cannot start");
            }
            asks
        });
        asks.try_send(asked).is_ok()
    }
}

/// Has `ask` ask `windows` to close, or once one was asked, only those of them that are `left`: a window that
/// opens later may be a question about that. Gives those that would not hear it, as each waits for the answer
/// to a dialog, once any was asked.
fn ask_each(
    mut windows: Vec<usize>,
    left: Option<&[usize]>,
    ask: impl Fn(usize) -> bool,
) -> Option<Vec<usize>> {
    if let Some(left) = left {
        windows.retain(|window| left.contains(window));
    }
    let found = windows.len();
    windows.retain(|&window| !ask(window));
    (left.is_some() || windows.len() < found).then_some(windows)
}

impl Running {
    fn became(&mut self, instance: &InstanceId, became: Became) {
        self.news.push(News::Native(instance.clone(), became));
    }
}

/// Does what is `asked`, one after the other, until the desk ends. A check, of which the desk asks one for
/// each of its apps, waits until nothing else does.
fn answer(asked: &Receiver<Ask>, programs: &Programs, running: &Mutex<Running>) {
    let mut checks = VecDeque::new();
    while let Some(ask) = next(asked, &mut checks) {
        match ask {
            Ask::Check(app, native) => {
                let why = programs.find(&native).err().map(|why| why.reason);
                lock(running).news.push(News::Checked(app, why));
            }
            Ask::Begin(instance, native, pass) => {
                let started = programs.start(&native, pass.as_ref());
                let mut running = lock(running);
                let became = match started {
                    Ok((job, path)) => {
                        let app = App { job, left: None };
                        running.apps.insert(instance.clone(), app);
                        Became::Started(path)
                    }
                    Err(why) => Became::Refused(why),
                };
                running.became(&instance, became);
            }
            Ask::Front(instance) => {
                let processes = lock(running)
                    .apps
                    .get(&instance)
                    .map(|app| processes(&app.job));
                if !bring_to_front(&processes.unwrap_or_default()) {
                    tracing::warn!(%instance, "a native app has no window to bring to the front");
                }
            }
        }
    }
}

/// What to do next of what is `asked`, with the `checks` put off, or `None` once the desk has ended.
fn next(asked: &Receiver<Ask>, checks: &mut VecDeque<Ask>) -> Option<Ask> {
    loop {
        let ask = match asked.try_recv() {
            Err(TryRecvError::Disconnected) => return None,
            Err(TryRecvError::Empty) if checks.is_empty() => asked.recv().ok()?,
            Err(TryRecvError::Empty) => return checks.pop_front(),
            Ok(ask) => ask,
        };
        if !matches!(ask, Ask::Check(..)) {
            return Some(ask);
        }
        checks.push_back(ask);
    }
}

/// The processes of `job`, or none if Windows does not say.
fn processes(job: &Job) -> Vec<u32> {
    let processes = job.processes();
    let processes = processes.inspect_err(|error| tracing::warn!(%error, "cannot tell what runs"));
    processes.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use qordia_manifest::{NativePath, Takes};

    use super::*;

    #[test]
    fn what_the_user_waits_for_goes_before_the_checks() {
        let (asks, asked) = sync_channel(4);
        let native = Native {
            path: NativePath::Registered("risk.exe".to_owned()),
            arguments: Vec::new(),
            one: false,
            closes_with_desk: false,
            takes: Takes::Nothing,
        };
        for app in ["risk", "sheet"] {
            let app = AppId::parse(app).unwrap();
            asks.send(Ask::Check(app, native.clone())).unwrap();
        }
        let front = InstanceId::parse("front").unwrap();
        asks.send(Ask::Front(front)).unwrap();
        let mut checks = VecDeque::new();
        let mut next = || next(&asked, &mut checks);
        assert!(matches!(next(), Some(Ask::Front(_))));
        for app in ["risk", "sheet"] {
            assert!(matches!(next(), Some(Ask::Check(id, _)) if id.as_str() == app));
        }
        drop(asks);
        assert!(next().is_none(), "the desk has ended");
    }

    #[test]
    fn each_window_is_asked_once_and_one_with_a_dialog_later() {
        let busy = |window| window != 2;
        assert_eq!(ask_each(vec![], None, busy), None, "it has none yet");
        assert_eq!(ask_each(vec![2], None, busy), None, "nor asked any");
        let left = ask_each(vec![1, 2], None, busy);
        assert_eq!(left, Some(vec![2]));
        assert_eq!(ask_each(vec![1, 2], left.as_deref(), busy), left);
        let ask = |window| {
            assert_eq!(window, 2, "1 was asked, and 3 is a question of 1");
            true
        };
        assert_eq!(ask_each(vec![1, 2, 3], left.as_deref(), ask), Some(vec![]));
    }
}
