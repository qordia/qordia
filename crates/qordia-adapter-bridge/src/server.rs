//! The bridge's server: a WebSocket on the loopback interface, at a port the system picks, on a
//! thread of its own, and the bridge file that says where, both until the bridge closes.

use std::io;
use std::net::{Ipv4Addr, TcpListener as StdListener};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::{self, JoinHandle};

use core::time::Duration;
use qordia_core::{AppId, Limit};
use qordia_types::{BridgeDesk, BridgeFile};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, oneshot};

use crate::clients::Clients;
use crate::connection;
use crate::desk::Desk;
use crate::file::{bridge_file, remove_bridge_file, write_bridge_file};
use crate::launcher::Launcher;
use crate::secrets::Secrets;
use crate::work::{self, Work, Worker};

/// How long the bridge waits before it accepts again, once accepting failed.
const AFTER_FAILURE: Duration = Duration::from_millis(100);

/// What a desk's bridge serves, and where it says so.
pub struct Programs {
    /// The desk, as the bridge file names it.
    pub desk: BridgeDesk,
    /// Its apps that programs join as, each of which gets a secret.
    pub apps: Vec<AppId>,
    /// The folder of bridge files, where this desk's is `<desk id>.json`.
    pub folder: PathBuf,
    /// What starts the programs of its extensions and native apps, as the runtime's `Processes` port.
    pub launcher: Arc<Launcher>,
}

/// What every connection shares.
pub(crate) struct Shared {
    pub(crate) secrets: Secrets,
    pub(crate) launcher: Arc<Launcher>,
    pub(crate) clients: Arc<Clients>,
    pub(crate) queue: mpsc::Sender<Work>,
    /// The port the bridge listens at, which a request's `Host` must name.
    pub(crate) port: u16,
    /// The connections that have yet to say which app they are.
    pub(crate) greeting: AtomicUsize,
}

/// The bridge, while it is open.
pub struct Server {
    url: String,
    file: PathBuf,
    launcher: Arc<Launcher>,
    stop: Option<oneshot::Sender<()>>,
    threads: Vec<JoinHandle<()>>,
}

impl Server {
    /// Where programs connect: `ws://127.0.0.1:<port>`.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }
}

/// Closing the bridge ends the programs of extensions and removes its file, then drops its
/// connections once the desk has done the work they gave it.
impl Drop for Server {
    fn drop(&mut self) {
        self.launcher.closed();
        remove_bridge_file(&self.file);
        if let Some(stop) = self.stop.take()
            && stop.send(()).is_err()
        {
            tracing::debug!("the bridge's network thread had ended already");
        }
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                tracing::error!("a thread of the bridge failed");
            }
        }
    }
}

/// A connection that has yet to say which app it is, counted while it greets.
pub(crate) struct Greeting(pub(crate) Arc<Shared>);

impl Drop for Greeting {
    fn drop(&mut self) {
        self.0.greeting.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Opens the bridge of `desk` for `programs` on the loopback interface, with a fresh secret from
/// their launcher's entropy for each app, and writes the bridge file. `clients` is the runtime's
/// `Bridge` port.
///
/// # Errors
///
/// When there is no randomness, the bridge cannot listen, its threads cannot start, or the file
/// cannot be written.
pub fn open(desk: Arc<dyn Desk>, clients: Arc<Clients>, programs: Programs) -> io::Result<Server> {
    let entropy = &*programs.launcher.entropy;
    let (secrets, given) = Secrets::new(&programs.apps, entropy).map_err(io::Error::other)?;
    let listener = StdListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let worker = Worker {
        desk,
        clients: Arc::clone(&clients),
    };
    let (queue, working) = work::start(worker)?;
    let greeting = AtomicUsize::new(0);
    let launcher = programs.launcher;
    let shared = Arc::new(Shared {
        secrets,
        launcher: Arc::clone(&launcher),
        clients,
        queue,
        port,
        greeting,
    });
    let (stop, stopped) = oneshot::channel();
    let thread = thread::Builder::new().name("qordia-bridge".to_owned());
    let network = thread.spawn(move || serve(listener, shared, stopped))?;
    let server = Server {
        url: format!("ws://127.0.0.1:{port}"),
        file: bridge_file(&programs.folder, &programs.desk.id),
        launcher,
        stop: Some(stop),
        threads: vec![network, working],
    };
    let pid = u64::from(std::process::id());
    let (desk, url) = (programs.desk, server.url.clone());
    write_bridge_file(
        &server.file,
        &BridgeFile {
            apps: given,
            desk,
            pid,
            url,
        },
    )?;
    server.launcher.opened(&server.url);
    Ok(server)
}

/// Accepts connections on `listener` until `stopped`.
fn serve(listener: StdListener, shared: Arc<Shared>, stopped: oneshot::Receiver<()>) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let runtime = match runtime {
        Ok(runtime) => runtime,
        Err(error) => return tracing::error!(%error, "the bridge cannot start"),
    };
    runtime.block_on(async move {
        let listener = match TcpListener::from_std(listener) {
            Ok(listener) => listener,
            Err(error) => return tracing::error!(%error, "the bridge cannot listen"),
        };
        tokio::select! {
            _ = stopped => {}
            () = accept(&listener, &shared) => {}
        }
    });
}

/// Accepts each connection, while at most [`Limit::BridgeClients`] have yet to say which app they
/// are: past that, a connection is closed unread. The runtime caps the programs that have joined.
async fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                let count = shared
                    .greeting
                    .fetch_add(1, Ordering::Relaxed)
                    .saturating_add(1);
                let greeting = Greeting(Arc::clone(shared));
                if count <= Limit::BridgeClients.max() {
                    tokio::spawn(connection::serve(stream, greeting));
                } else {
                    tracing::debug!(
                        "the bridge closed a connection, as too many have yet to greet"
                    );
                }
            }
            Err(error) => {
                tracing::warn!(%error, "the bridge cannot accept a connection");
                tokio::time::sleep(AFTER_FAILURE).await;
            }
        }
    }
}
