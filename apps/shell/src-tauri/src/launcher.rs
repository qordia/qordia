//! What a runtime the launcher started does for it (ADR 0021): it says when its desk is up, which
//! the launcher waits for, and keeps the user's runtimes up to date while the desk runs.

use std::sync::Arc;

use qordia_adapter_http::{FETCH_TIMEOUT, HttpFetch, Network, SystemClock};
use qordia_adapter_releases::{FolderStore, Published, user_folder};
use qordia_audit::Auditor;
use qordia_core::Clock;
use qordia_policy::Policies;
use qordia_releases::{Fact, RuntimeStore};
use qordia_runtime::{Installed, keep_updated, release_rules};
use semver::Version;

/// Records, away from the thread that calls it, that the desk is up on the runtime `running`,
/// which the launcher installed for `installed` started; then checks for updates as `policies`
/// say, over `network`, with `audit` recording each it applies or refuses. What fails is only
/// logged, as the desk runs either way.
pub(crate) fn desk_up(
    installed: Installed,
    running: Version,
    (policies, network, audit): (&Policies, &Network, &Arc<Auditor>),
) {
    let fetch = HttpFetch::new(network, FETCH_TIMEOUT);
    let (policies, audit) = (policies.clone(), Arc::clone(audit));
    let thread = std::thread::Builder::new().name("qordia-launcher".to_owned());
    let spawned = thread.spawn(move || {
        let Some(user) = user_folder() else {
            tracing::warn!("the launcher cannot be told that the desk is up");
            return;
        };
        let store = FolderStore::new(user, None);
        if let Err(error) = store.record(&Fact::Up(running.clone()), SystemClock.now()) {
            tracing::warn!(%error, "the launcher cannot be told that the desk is up");
        }
        match fetch {
            Ok(fetch) => {
                keep_up_to_date((&store, &fetch), installed, &policies, (&running, &audit));
            }
            Err(error) => tracing::warn!(%error, "Qordia is not updated while the desk runs"),
        }
    });
    if let Err(error) = spawned {
        tracing::warn!(%error, "the launcher is not told that the desk is up, nor Qordia updated");
    }
}

/// Checks for updates of the runtimes in `store`, fetched with `fetch`, as `policies` say where the
/// launcher was installed for `installed`, while the desk runs on `running`, with `audit` recording
/// each applied or refused.
fn keep_up_to_date(
    (store, fetch): (&FolderStore, &HttpFetch),
    installed: Installed,
    policies: &Policies,
    (running, audit): (&Version, &Auditor),
) {
    let published = match Published::qordia(policies.update_mirror()) {
        Ok(published) => published,
        Err(error) => {
            tracing::warn!(%error, "Qordia is not updated while the desk runs");
            return;
        }
    };
    let releases = published.releases(store, &SystemClock, fetch);
    let rules = release_rules(policies, installed.unset_update_mode());
    let check = || tauri::async_runtime::block_on(releases.check_for_update(&rules));
    keep_updated(check, running, audit);
}
