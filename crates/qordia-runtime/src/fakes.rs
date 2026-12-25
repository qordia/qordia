//! Fakes of the runtime's own ports, for tests.

use std::sync::Mutex;

use qordia_agents::OutsideRequest;
use qordia_core::{AppId, InstanceId, lock};
use qordia_fdc3::fakes::RecordingTransport;
use qordia_fdc3::{AgentMessage, Transport};
use qordia_manifest::Hotkey;
use qordia_types::PlatformError;
use serde_json::Value;

use crate::events::{Bridge, Event, EventSink, Hotkeys, SystemNotifier};
use crate::outbound::{Credential, Outbound, OutboundId};
use crate::processes::{Ended, Processes, Program};

/// Records every event, as pages get it, with the instances that may hear of it.
#[derive(Debug, Default)]
pub struct RecordingEvents(Mutex<Vec<(Value, Vec<InstanceId>)>>);

impl RecordingEvents {
    /// The events since the last look.
    pub fn take(&self) -> Vec<(Value, Vec<InstanceId>)> {
        core::mem::take(&mut *lock(&self.0))
    }
}

impl EventSink for RecordingEvents {
    fn publish(&self, event: &Event, audience: &[InstanceId]) {
        let event = serde_json::to_value(event).unwrap_or_default();
        lock(&self.0).push((event, audience.to_vec()));
    }
}

/// Records the title and body of every notification the operating system is asked to show.
#[derive(Debug, Default)]
pub struct RecordingNotifier(Mutex<Vec<(String, String)>>);

impl RecordingNotifier {
    /// The notifications since the last look.
    pub fn take(&self) -> Vec<(String, String)> {
        core::mem::take(&mut *lock(&self.0))
    }
}

impl SystemNotifier for RecordingNotifier {
    fn notify(&self, title: &str, body: &str) {
        lock(&self.0).push((title.to_owned(), body.to_owned()));
    }
}

/// Something the [`Outbound`] port was asked for.
#[derive(Debug)]
pub enum Wanted {
    /// [`Outbound::send`].
    Sent(OutboundId, OutsideRequest, Option<Credential>),
    /// [`Outbound::more`].
    More(OutboundId),
    /// [`Outbound::end`].
    Ended(OutboundId),
}

/// Records what the runtime asks of models and MCP servers, for a test to report on.
#[derive(Debug, Default)]
pub struct RecordingOutbound(Mutex<Vec<Wanted>>);

impl RecordingOutbound {
    /// What was asked for since the last look.
    pub fn take(&self) -> Vec<Wanted> {
        core::mem::take(&mut *lock(&self.0))
    }
}

impl Outbound for RecordingOutbound {
    fn send(&self, id: OutboundId, request: OutsideRequest, credential: Option<Credential>) {
        lock(&self.0).push(Wanted::Sent(id, request, credential));
    }

    fn more(&self, id: OutboundId) {
        lock(&self.0).push(Wanted::More(id));
    }

    fn end(&self, id: OutboundId) {
        lock(&self.0).push(Wanted::Ended(id));
    }
}

/// Records each set of hotkeys the operating system is asked for, as text.
#[derive(Debug, Default)]
pub struct RecordingHotkeys(Mutex<Vec<Vec<String>>>);

impl RecordingHotkeys {
    /// The sets asked for since the last look.
    pub fn take(&self) -> Vec<Vec<String>> {
        core::mem::take(&mut *lock(&self.0))
    }
}

impl Hotkeys for RecordingHotkeys {
    fn set(&self, keys: &[Hotkey]) {
        lock(&self.0).push(keys.iter().map(ToString::to_string).collect());
    }
}

/// Records what the bridge is asked to do: the agent's messages to programs, the events published
/// to them, and the connections it is asked to end, with why.
#[derive(Debug, Default)]
pub struct RecordingBridge {
    /// The agent's messages.
    pub sent: RecordingTransport,
    /// The events, as programs get them.
    pub events: RecordingEvents,
    ended: Mutex<Vec<(InstanceId, PlatformError)>>,
}

impl RecordingBridge {
    /// The connections asked to end since the last look.
    pub fn take_ended(&self) -> Vec<(InstanceId, PlatformError)> {
        core::mem::take(&mut *lock(&self.ended))
    }
}

impl Transport for RecordingBridge {
    fn send(&self, instance: &InstanceId, message: &AgentMessage) {
        self.sent.send(instance, message);
    }
}

impl EventSink for RecordingBridge {
    fn publish(&self, event: &Event, audience: &[InstanceId]) {
        self.events.publish(event, audience);
    }
}

impl Bridge for RecordingBridge {
    fn disconnect(&self, instance: &InstanceId, error: &PlatformError) {
        lock(&self.ended).push((instance.clone(), error.clone()));
    }
}

/// Processes that run nothing: each start is recorded and given the next pid, from 1001, and each
/// process ends when the test says or once it is stopped.
#[derive(Debug, Default)]
pub struct FakeProcesses(Mutex<Launched>);

#[derive(Debug, Default)]
struct Launched {
    /// Each start, by extension id, and its pid.
    started: Vec<(String, u32)>,
    stopped: Vec<u32>,
    ended: Vec<Ended>,
    /// Why starts fail, while they do.
    refused: Option<String>,
    /// Whether the desk's bridge is open.
    ready: bool,
}

impl FakeProcesses {
    /// The desk's bridge opens, so programs may start.
    pub fn open(&self) {
        lock(&self.0).ready = true;
    }

    /// The starts so far: by extension id, and their pids.
    pub fn started(&self) -> Vec<(String, u32)> {
        lock(&self.0).started.clone()
    }

    /// The processes stopped so far.
    pub fn stopped(&self) -> Vec<u32> {
        lock(&self.0).stopped.clone()
    }

    /// The process `pid` ends, with `code` if given.
    pub fn end(&self, pid: u32, code: Option<i32>) {
        lock(&self.0).ended.push(Ended { pid, code });
    }

    /// Starts fail as `why` says from now on, or succeed again with `None`.
    pub fn refuse(&self, why: Option<&str>) {
        lock(&self.0).refused = why.map(str::to_owned);
    }
}

impl Processes for FakeProcesses {
    fn start(&self, extension: &AppId, _: &Program) -> Result<u32, String> {
        let mut processes = lock(&self.0);
        if let Some(why) = &processes.refused {
            return Err(why.clone());
        }
        let pid = 1001 + u32::try_from(processes.started.len()).unwrap_or(u32::MAX - 1001);
        processes.started.push((extension.to_string(), pid));
        Ok(pid)
    }

    fn ready(&self) -> bool {
        lock(&self.0).ready
    }

    fn stop(&self, pid: u32) {
        let mut processes = lock(&self.0);
        processes.stopped.push(pid);
        processes.ended.push(Ended { pid, code: None });
    }

    fn ended(&self) -> Vec<Ended> {
        core::mem::take(&mut lock(&self.0).ended)
    }
}
