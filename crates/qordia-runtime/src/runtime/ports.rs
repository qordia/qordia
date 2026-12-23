//! The ports the runtime drives.

use std::sync::Arc;

use qordia_audit::{Auditor, Telemetry};
use qordia_auth::{Browser, Entropy, IdpClient, Presence, SecretStore};
use qordia_core::{Clock, IdGen};
use qordia_fdc3::Transport;
use qordia_theme::SystemAppearance;
use qordia_windows::WindowHost;
use qordia_workspace::StateStore;

use crate::events::{Bridge, EventSink, Hotkeys, SystemNotifier};
use crate::processes::Processes;
use crate::state::StateSync;

/// The adapters the runtime drives. Shared, so the composition root can keep a handle.
pub struct Ports {
    /// Opens and closes windows.
    pub host: Arc<dyn WindowHost>,
    /// Source of instance ids.
    pub ids: Arc<dyn IdGen>,
    /// Where events go.
    pub events: Arc<dyn EventSink>,
    /// The operating system's notifications.
    pub notifier: Arc<dyn SystemNotifier>,
    /// The keys the operating system gives the desk.
    pub hotkeys: Arc<dyn Hotkeys>,
    /// Carries the desktop agent's messages to app instances.
    pub transport: Arc<dyn Transport>,
    /// The desk's local bridge, unless machine policy closes it.
    pub bridge: Option<Arc<dyn Bridge>>,
    /// Starts the programs of the desk's extensions, with its bridge.
    pub processes: Option<Arc<dyn Processes>>,
    /// The time.
    pub clock: Arc<dyn Clock>,
    /// Talks to the sign-in provider.
    pub idp: Arc<dyn IdpClient>,
    /// Where the user signs in.
    pub browser: Arc<dyn Browser>,
    /// Keeps the session between runs.
    pub secrets: Arc<dyn SecretStore>,
    /// Whether the user is there.
    pub presence: Arc<dyn Presence>,
    /// Randomness for sign-ins.
    pub entropy: Arc<dyn Entropy>,
    /// Keeps layouts and state on this computer.
    pub state: Arc<dyn StateStore>,
    /// Keeps them for the user's other computers, if the manifest names a state service.
    pub sync: Option<StateSync>,
    /// Records what IT may have to account for.
    pub audit: Arc<Auditor>,
    /// Where spans go, if policy wants traces.
    pub telemetry: Option<Arc<dyn Telemetry>>,
    /// How the operating system asks apps to look.
    pub appearance: Arc<dyn SystemAppearance>,
}
