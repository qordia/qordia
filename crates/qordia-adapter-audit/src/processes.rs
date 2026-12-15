//! The memory and processor time of the runtime's processes, for metrics: its own, its webviews',
//! and among those each app's. Only those figures are refreshed. A webview's process is known by its
//! name and its parents, never by its command line, path or environment.

use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use qordia_audit::{Attribute, Measure, Metric, Value};
use qordia_core::{AppId, Timestamp};
use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System};

/// The names webview processes start with: WebView2's on Windows, and `WebKitGTK`'s on Linux. On
/// macOS, the webviews' processes are not the runtime's children.
const WEBVIEWS: [&str; 2] = ["msedgewebview2", "webkit"];

/// How far up a webview's process may be from the runtime: WebView2's browser process is its
/// child, and the renderers are the browser's.
const GENERATIONS: usize = 3;

/// Reads the runtime's processes, a round apart.
pub struct Processes {
    system: System,
    me: Pid,
    /// The processor time each process had used at the last reading, in milliseconds.
    used: BTreeMap<Pid, u64>,
    /// When that was, by a clock that does not move with the computer's.
    read_at: Option<Instant>,
}

/// What one of the runtime's processes used, or some of them together.
#[derive(Clone, Copy, Default)]
struct Usage {
    memory: u64,
    /// Processor time since the last reading, in milliseconds.
    processor: u64,
}

impl Processes {
    /// A reader that has not read yet. `None` when the operating system does not say.
    #[must_use]
    pub fn new() -> Option<Self> {
        let me = sysinfo::get_current_pid().ok()?;
        let system = System::new()
            .inspect_err(|error| tracing::warn!(%error, "cannot read the runtime's processes"))
            .ok()?;
        Some(Self {
            system,
            me,
            used: BTreeMap::new(),
            read_at: None,
        })
    }

    /// The memory and number of each group of processes, `at`, the memory of each of `apps`, which
    /// names the ids of its processes, and the processor time they used since the last sample, except
    /// in the first. A process started since then counts all the time it used.
    pub fn sample(&mut self, at: Timestamp, apps: &BTreeMap<AppId, BTreeSet<u32>>) -> Vec<Metric> {
        let since = self.read_at.map(|read_at| read_at.elapsed());
        let used = self.refresh();
        let (runtime, webviews): (Vec<_>, Vec<_>) =
            used.iter().partition(|(pid, _)| **pid == self.me);
        let mut metrics = Vec::new();
        for (group, processes) in [("runtime", runtime), ("webview", webviews)] {
            let of = Attribute::processes(group);
            metrics.push(Metric::count(
                Measure::Processes,
                processes.len(),
                at,
                of.clone(),
            ));
            let total = Usage::sum(processes.into_iter().map(|(_, usage)| usage));
            metrics.extend(total.metrics([Measure::Memory, Measure::Processor], &of, since, at));
        }
        for (app, processes) in apps {
            let total = Usage::sum(
                processes
                    .iter()
                    .filter_map(|pid| used.get(&Pid::from_u32(*pid))),
            );
            let measures = [Measure::AppMemory, Measure::AppProcessor];
            metrics.extend(total.metrics(measures, &Attribute::app(app), since, at));
        }
        metrics
    }

    /// What the runtime's process and each of its webviews' used since the last reading.
    fn refresh(&mut self) -> BTreeMap<Pid, Usage> {
        let kind = ProcessRefreshKind::nothing()
            .with_memory()
            .with_cpu()
            .without_tasks();
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
        let (mut used, mut since) = (BTreeMap::new(), BTreeMap::new());
        for (pid, process) in self.system.processes() {
            if *pid != self.me && !self.is_webview(process) {
                continue;
            }
            let total = process.accumulated_cpu_time();
            let before = self.used.get(pid).copied().unwrap_or(0);
            let usage = Usage {
                memory: process.memory(),
                processor: total.saturating_sub(before),
            };
            since.insert(*pid, usage);
            used.insert(*pid, total);
        }
        (self.used, self.read_at) = (used, Some(Instant::now()));
        since
    }

    /// Whether `process` is one of the runtime's webviews.
    fn is_webview(&self, process: &Process) -> bool {
        let name = process.name().to_string_lossy().to_ascii_lowercase();
        if !WEBVIEWS.iter().any(|webview| name.starts_with(webview)) {
            return false;
        }
        let mut parent = process.parent();
        for _ in 0..GENERATIONS {
            match parent {
                Some(pid) if pid == self.me => return true,
                Some(pid) => parent = self.system.process(pid).and_then(Process::parent),
                None => return false,
            }
        }
        false
    }
}

impl Usage {
    fn sum<'a>(processes: impl Iterator<Item = &'a Self>) -> Self {
        processes.fold(Self::default(), |total, process| Self {
            memory: total.memory.saturating_add(process.memory),
            processor: total.processor.saturating_add(process.processor),
        })
    }

    /// Its memory as the first of `measures`, `of` what used it, `at`, and its processor time as the
    /// other: in percent of one core, of the time `since` the last reading, if there was one.
    fn metrics(
        self,
        [memory, processor]: [Measure; 2],
        of: &Attribute,
        since: Option<Duration>,
        at: Timestamp,
    ) -> impl Iterator<Item = Metric> {
        let memory = Metric::new(memory, Value::Whole(self.memory), at, of.clone());
        let percent = since.map(|since| {
            let used = Duration::from_millis(self.processor).as_secs_f64();
            100.0 * used / since.as_secs_f64().max(0.001)
        });
        let processor =
            percent.map(|percent| Metric::new(processor, Value::Real(percent), at, of.clone()));
        [memory].into_iter().chain(processor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The readings of `whose` among `metrics`.
    fn of(metrics: &[Metric], whose: Attribute) -> Vec<(Measure, Value)> {
        let whose = [whose];
        let found = metrics.iter().filter(|metric| metric.attributes == whose);
        found.map(|metric| (metric.measure, metric.value)).collect()
    }

    #[test]
    fn the_runtime_is_one_process_whose_work_is_counted_from_the_second_sample() {
        let mut processes = Processes::new().unwrap();
        let at = Timestamp::from_millis(1_000);
        let blotter = AppId::parse("blotter").unwrap();
        // Process 0 is none of the runtime's.
        let apps = BTreeMap::from([(blotter.clone(), BTreeSet::from([std::process::id(), 0]))]);
        let first = processes.sample(at, &apps);
        let runtime = of(&first, Attribute::processes("runtime"));
        assert_eq!(runtime[0], (Measure::Processes, Value::Whole(1)));
        let (Measure::Memory, Value::Whole(bytes @ 1..)) = runtime[1] else {
            panic!("{first:?}")
        };
        let app = of(&first, Attribute::app(&blotter));
        assert_eq!(app, [(Measure::AppMemory, Value::Whole(bytes))]);
        assert_eq!(
            runtime.len(),
            2,
            "no processor time without a reading before"
        );
        assert_eq!(
            of(&first, Attribute::processes("webview"))[0],
            (Measure::Processes, Value::Whole(0))
        );

        let busy = Instant::now();
        while busy.elapsed() < Duration::from_millis(300) {
            core::hint::black_box(busy.elapsed());
        }
        let second = processes.sample(at, &apps);
        let (Measure::Processor, Value::Real(percent)) =
            of(&second, Attribute::processes("runtime"))[2]
        else {
            panic!("{second:?}")
        };
        let app = of(&second, Attribute::app(&blotter))[1];
        assert_eq!(app, (Measure::AppProcessor, Value::Real(percent)));
        assert!(
            percent > 20.0,
            "300 ms of work is {percent}% of the time since"
        );
    }
}
