//! The desk's local bridge, where programs outside it, such as Node.js services, join it as its
//! apps of `type` `other`, and the programs of its extensions, which it starts, join it as those
//! (docs/bridge.md). Policy may close it (`BridgeEnabled`), and so start no extension.

use std::sync::{Arc, Mutex};

use qordia_adapter_bridge::{Clients, Launcher, Programs, Server, forget_bridge_file, open};
use qordia_adapter_http::SystemClock;
use qordia_adapter_tauri::desk_ends;
use qordia_auth::Entropy;
use qordia_core::{AppId, lock};
use qordia_manifest::Manifest;
use qordia_policy::Policies;
use qordia_runtime::{Bridge as BridgePort, Processes, Runtime};
use qordia_types::BridgeDesk;
use tauri::{App, AppHandle, Manager, RunEvent};

use crate::folders::Kept;

/// The bridge a desk opens once its runtime runs: what it serves, and the runtime's `Bridge` port.
pub(crate) struct Bridge {
    programs: Programs,
    clients: Arc<Clients>,
}

impl Bridge {
    /// The bridge of `manifest`'s desk, whose programs get secrets from `entropy`, unless it has
    /// no app of `type` `other` and no extension, `policies` close the bridge, or the runtime has
    /// no folder for its file among what it `kept`.
    pub(crate) fn of(
        manifest: &Manifest,
        policies: &Policies,
        kept: &Kept,
        entropy: Arc<dyn Entropy>,
    ) -> Option<Self> {
        let folder = kept.bridge()?;
        // A desk that crashed with its bridge open left its file behind, naming a port that may
        // now be another program's.
        forget_bridge_file(&folder, manifest.desk_id());
        let apps = manifest
            .apps()
            .iter()
            .filter(|app| !app.source.has_windows());
        let apps: Vec<AppId> = apps.map(|app| app.id.clone()).collect();
        if !policies.bridge() || (apps.is_empty() && manifest.extensions().is_empty()) {
            return None;
        }
        let desk = BridgeDesk {
            id: manifest.desk_id().to_owned(),
            name: manifest.platform().name.clone(),
        };
        let launcher = Arc::new(Launcher::new(entropy));
        let programs = Programs {
            desk,
            apps,
            folder,
            launcher,
        };
        let clients = Arc::new(Clients::new(Arc::new(SystemClock)));
        Some(Self { programs, clients })
    }

    /// The runtime's `Bridge` port.
    pub(crate) fn port(&self) -> Arc<dyn BridgePort> {
        self.clients.clone()
    }

    /// The runtime's `Processes` port, which starts the programs of extensions.
    pub(crate) fn processes(&self) -> Arc<dyn Processes> {
        self.programs.launcher.clone()
    }
}

/// Opens `bridge`, if there is one, for `runtime`, which starts extensions once it is open. A desk
/// whose bridge cannot open runs without it, and without them.
pub(crate) fn open_bridge(app: &App, runtime: &Arc<Runtime>, bridge: Option<Bridge>) {
    let Some(Bridge { programs, clients }) = bridge else {
        return;
    };
    match open(Arc::<Runtime>::clone(runtime), clients, programs) {
        Ok(server) => {
            tracing::info!(url = server.url(), "the desk's local bridge is open");
            app.manage(Mutex::new(Some(server)));
        }
        Err(error) => tracing::error!(%error, "the desk's local bridge cannot open"),
    }
}

/// Closes the bridge, which ends the programs of extensions and removes its file, if `event` says
/// the desk ends.
pub(crate) fn hear(app: &AppHandle, event: &RunEvent) {
    if desk_ends(event)
        && let Some(bridge) = app.try_state::<Mutex<Option<Server>>>()
    {
        drop(lock(&bridge).take());
    }
}
