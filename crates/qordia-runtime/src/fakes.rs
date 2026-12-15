//! Fakes of the runtime's own ports, for tests.

use std::sync::Mutex;

use qordia_core::{InstanceId, lock};
use qordia_fdc3::fakes::RecordingTransport;
use qordia_fdc3::{AgentMessage, Transport};
use qordia_manifest::Hotkey;
use qordia_types::PlatformError;
use serde_json::Value;

use crate::events::{Bridge, Event, EventSink, Hotkeys, SystemNotifier};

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
