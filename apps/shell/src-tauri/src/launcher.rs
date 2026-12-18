//! What a runtime the launcher started does for it (ADR 0021): it says when its desk is up, which
//! the launcher waits for.

use qordia_adapter_http::SystemClock;
use qordia_adapter_releases::{FolderStore, user_folder};
use qordia_core::Clock;
use qordia_releases::{Fact, RuntimeStore};
use semver::Version;

/// Records, away from the thread that calls it, that the desk is up on the runtime `version`.
/// What fails is only logged, as the desk runs either way.
pub(crate) fn desk_up(version: Version) {
    std::thread::spawn(move || {
        let Some(user) = user_folder() else {
            tracing::warn!("the launcher cannot be told that the desk is up");
            return;
        };
        let store = FolderStore::new(user, None);
        if let Err(error) = store.record(&Fact::Up(version), SystemClock.now()) {
            tracing::warn!(%error, "the launcher cannot be told that the desk is up");
        }
    });
}
