//! Streams of changes to documents, for the desks that listen.

use std::collections::HashMap;
use std::sync::Mutex;

use qordia_core::{CoreError, Limit, lock};
use qordia_types::state_v1::DocumentChanged;
use qordia_workspace::{Owner, Place, PlatformId, UserKey};
use tokio::sync::broadcast::{Receiver, Sender};

/// How many changes a stream may be behind. One that is further behind ends.
const BEHIND: usize = 64;

/// Who listens for changes to the documents that one user sees on one desk.
#[derive(Default)]
pub(crate) struct Listeners(Mutex<HashMap<(PlatformId, UserKey), Sender<DocumentChanged>>>);

impl Listeners {
    /// Changes to the documents that `user` sees on `desk`, from now on. Each stream has one
    /// receiver.
    ///
    /// # Errors
    ///
    /// [`CoreError::LimitExceeded`] when the user has too many streams of changes open.
    pub(crate) fn listen(
        &self,
        desk: PlatformId,
        user: UserKey,
    ) -> Result<Receiver<DocumentChanged>, CoreError> {
        let mut listeners = lock(&self.0);
        listeners.retain(|_, sender| sender.receiver_count() > 0);
        let theirs = listeners.iter().filter(|((_, of), _)| *of == user);
        let open: usize = theirs.map(|(_, sender)| sender.receiver_count()).sum();
        Limit::LiveStreamsPerUser.check(open + 1)?;
        let sender = listeners.entry((desk, user));
        Ok(sender.or_insert_with(|| Sender::new(BEHIND)).subscribe())
    }

    /// Tells those who may see the documents in `place` that they changed: everyone on the desk, if
    /// they are the team's, whose desks then look for what changed for them.
    pub(crate) fn changed(&self, place: &Place) {
        let Some((scope, kind)) = place.synced() else {
            return;
        };
        let tell = |sender: &Sender<DocumentChanged>| {
            let kind = kind.into();
            let _nobody_listens = sender.send(DocumentChanged { kind, scope });
        };
        let listeners = lock(&self.0);
        if let Owner::User(user) = &place.owner {
            let theirs = listeners.get(&(place.desk.clone(), user.clone()));
            theirs.into_iter().for_each(tell);
        } else {
            let on_desk = listeners
                .iter()
                .filter(|((desk, _), _)| *desk == place.desk);
            on_desk.for_each(|(_, sender)| tell(sender));
        }
    }
}
