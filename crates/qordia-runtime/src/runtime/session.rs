//! The user's session: what asks for it, what it does to the desk's windows, and the provider,
//! browser and secret store behind it. A desk whose manifest has no `auth` is always active, and
//! shows no session to its pages.

use core::time::Duration;
use std::collections::BTreeSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, MutexGuard};

use qordia_audit::{Auditor, Event as Audited, Identity};
use qordia_auth::{Action, AppScopes, AuthError, Broker, Input, Report, SecretString, Secrets};
use qordia_core::{InstanceId, Timestamp, lock};
use qordia_types::session_v1::{SessionEvent, SessionEventType, SessionState};
use qordia_workspace::UserKey;

use qordia_modules::Slot;

use super::Runtime;
use super::answers::{Answer, Reply};
use super::roles::log_roles;
use super::slots::Own;
use crate::error::{RuntimeError, to_platform_error};
use crate::events::Event;
#[cfg(not(target_arch = "wasm32"))]
use crate::startup::sign_in_link;

/// How long apps have to say goodbye once the user signs out.
const GOODBYE: Duration = Duration::from_secs(1);

/// The user's session, as the rest of the desk sees it.
pub(super) struct Session {
    state: SessionState,
    since: Timestamp,
    /// Whose it is, or was last.
    user: UserKey,
    /// The same, as audit records name them.
    identity: Option<Identity>,
}

impl Session {
    /// The session of a desk that has just started, which `broker` drives if users sign in.
    pub(super) fn new(broker: Option<&Broker<Reply>>) -> Self {
        Self {
            state: broker.map_or(SessionState::Active, Broker::state),
            since: Timestamp::EPOCH,
            user: UserKey::anyone(),
            identity: None,
        }
    }
}

impl Runtime {
    /// Starts the desk. It goes on with the session of an earlier run, or asks the user to sign
    /// in. The host calls this once it can open windows. A headless desk opens none.
    pub fn start(&self) {
        if let Ok(mut broker) = self.broker() {
            let kept = self.ports.secrets.load(broker.entry());
            let kept = kept.inspect_err(|error| tracing::warn!(%error, "cannot read the session"));
            self.act(&mut broker, Input::Start(kept.ok().flatten()));
        }
        // Once the session is back, so the look is in the user's mode, and the keys theirs.
        self.start_theme();
        self.refresh_keys();
        self.retext();
        if self.headless {
            return;
        }
        // Not for a sign-in page that shows at once.
        if self.user().is_ok() {
            self.show_splash();
        }
        self.arrange(true);
        self.open_next();
    }

    /// Takes what the provider or the browser reports.
    pub fn on_auth_report(&self, report: Report) {
        self.tell(Input::Report(report));
    }

    /// The desk is started again with `args`: a sign-in link in them goes to the sign-in, and
    /// otherwise the desk's home shows.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn on_second_start(&self, args: &[String]) {
        if let Some(link) = sign_in_link(args) {
            return self.on_auth_report(Report::Redirected(link));
        }
        self.stay();
        self.show_home();
    }

    /// Ends the sign-in under way, if there is one.
    pub(super) fn cancel_sign_in(&self) {
        self.tell(Input::GiveUp(AuthError::Cancelled));
    }

    /// Gives `reply` an access token. Returns whose it is: once their session ends, none comes.
    pub(super) fn get_token(&self, scopes: AppScopes, reply: Reply) -> UserKey {
        let mut broker = self.broker();
        let user = lock(&self.session).user.clone();
        match &mut broker {
            Ok(broker) => self.drive(broker, Input::Token { scopes, reply }),
            Err(error) => reply(Err(to_platform_error(error))),
        }
        user
    }

    /// Sends the user to the provider. `reply` hears how that ends.
    pub(super) fn sign_in(&self, reply: Reply) {
        let prepared = self.broker().and_then(|broker| {
            let secrets = Secrets::new(self.manifest.desk_id(), &*self.ports.entropy);
            let secrets = secrets.map_err(AuthError::from)?;
            let redirect = broker.auth().redirect.clone();
            let redirect = match redirect.scheme() {
                "http" => self.ports.browser.listen(&redirect),
                _ => Ok(redirect),
            };
            Ok((broker, secrets, redirect.map_err(AuthError::from)?))
        });
        match prepared {
            Ok((mut broker, secrets, redirect)) => {
                let input = Input::SignIn {
                    redirect,
                    secrets,
                    reply,
                };
                self.drive(&mut broker, input);
            }
            Err(error) => reply(Err(to_platform_error(&error))),
        }
    }

    /// Lets time pass for the session. Once the user has signed out, apps close.
    pub(super) fn session_tick(&self) {
        self.tell(Input::Tick(self.ports.presence.idle_for()));
        if let Ok(broker) = self.broker()
            && self.uncleared.load(Ordering::Relaxed)
        {
            self.clear(broker.entry());
        }
        let Session { state, since, .. } = *lock(&self.session);
        if state == SessionState::SignedOut
            && self.ports.clock.now().saturating_since(since) >= GOODBYE
            && !self.is_saving()
        {
            self.close_apps();
            self.close_modules();
            if self.set_roles(&BTreeSet::new()) {
                self.refresh_keys();
                self.retext();
            }
        }
    }

    /// The state of the session.
    pub(super) fn session(&self) -> SessionState {
        lock(&self.session).state
    }

    /// The session, or `None` on a desk users do not sign in to.
    pub(super) fn session_if_any(&self) -> Option<SessionState> {
        self.broker.as_ref().map(|_| self.session())
    }

    /// The user, whose apps may open.
    ///
    /// # Errors
    ///
    /// [`AuthError::NotSignedIn`] when the desk is locked or signed out.
    pub(super) fn user(&self) -> Result<UserKey, RuntimeError> {
        self.signed_in().map(|(user, _)| user)
    }

    /// The signed-in user, and what audit records call them, if users sign in.
    ///
    /// # Errors
    ///
    /// As [`Self::user`].
    pub(super) fn signed_in(&self) -> Result<(UserKey, Option<Identity>), RuntimeError> {
        let session = lock(&self.session);
        match session.state {
            SessionState::Active => Ok((session.user.clone(), session.identity.clone())),
            _ => Err(AuthError::NotSignedIn.into()),
        }
    }

    /// Whose windows are on the desk, unless the user has signed out.
    pub(super) fn owner(&self) -> Option<UserKey> {
        let session = lock(&self.session);
        (session.state != SessionState::SignedOut).then(|| session.user.clone())
    }

    pub(super) fn tell(&self, input: Input<Reply>) {
        if let Ok(mut broker) = self.broker() {
            self.drive(&mut broker, input);
        }
        self.follow_tokens();
        self.check_approvals();
        self.open_next();
    }

    /// Gives the held broker one input, and lets the desk know if that changes the session.
    fn drive(&self, broker: &mut Broker<Reply>, input: Input<Reply>) {
        let (before, had) = (self.session(), self.admitted());
        if let Some(error) = self.act(broker, input) {
            // No browser, so nobody comes back from it.
            self.act(broker, Input::GiveUp(error));
        }
        let state = self.session();
        // Before the windows of a locked desk show again. A new session opens what it may itself.
        let goes_on = state == SessionState::Active && before != SessionState::SignedOut;
        let admitted = self.admitted();
        if goes_on && !Arc::ptr_eq(&admitted, &had) {
            self.looks_changed();
            if !admitted.is_same_desk(&had) {
                self.readmit();
            }
        }
        if state != before {
            let event = Event::Session(SessionEvent {
                type_: SessionEventType::SessionChanged,
                state,
            });
            let mut audience = self.audience(|_| true);
            audience.extend(self.clients_of(None, |_| true));
            self.announce(&event, &audience);
            // Each user has a mode, keys, a locale and channel signs of their own.
            self.looks_changed();
            self.refresh_keys();
            self.retext();
            if state == SessionState::SignedOut {
                self.drop_clients(true);
                self.forget_copy();
                let user = lock(&self.session).user.clone();
                self.save(user, None);
            }
            self.arrange(before == SessionState::SignedOut);
            self.wake_sync();
        }
    }

    /// Gives the held broker one input, and does what it wants. Returns why the browser did not
    /// open, if it did not.
    fn act(&self, broker: &mut Broker<Reply>, input: Input<Reply>) -> Option<AuthError> {
        let now = self.ports.clock.now();
        let actions = broker.handle(now, input);
        self.note(broker, now);
        let mut failed = None;
        for action in actions {
            match action {
                Action::Send(id, request) => self.ports.idp.send(id, broker.auth(), request),
                Action::Revoke(token) => self.ports.idp.revoke(broker.auth(), token),
                Action::Open(page) => failed = self.ports.browser.open(&page).err(),
                Action::Stop => self.ports.browser.stop(),
                Action::Save(session) => self.keep(broker.entry(), &session),
                Action::Clear => self.clear(broker.entry()),
                Action::KeepRoles(error) => tracing::warn!(
                    %error,
                    "the user's roles stay as they were, as no good ID token came"
                ),
                Action::Reply(reply, answer) => {
                    let answer = answer.map(|token| token.map_or(Answer::Passed, Answer::Token));
                    reply(answer.map_err(|error| to_platform_error(&error)));
                }
            }
        }
        failed.map(AuthError::from)
    }

    /// Notes the state of the session, before anyone who waited for it goes on.
    fn note(&self, broker: &Broker<Reply>, now: Timestamp) {
        let state = broker.state();
        // A locked desk keeps its windows, and one whose user has signed out until they close.
        let regranted = broker.roles().is_some_and(|roles| self.set_roles(roles));
        let mut session = lock(&self.session);
        let changed = session.state != state;
        if state == SessionState::Active && (changed || regranted) {
            log_roles(broker);
        }
        if !changed {
            return;
        }
        (session.state, session.since) = (state, now);
        if let Some(subject) = broker.subject() {
            let issuer = &broker.auth().issuer;
            session.user = UserKey::of(issuer, subject);
            session.identity = Some(Identity {
                issuer: issuer.clone(),
                id: subject.to_owned(),
            });
        }
        audit_session(&self.ports.audit, session.identity.as_ref(), state);
    }

    /// Keeps the session for the next start, unless the user is about to be signed out. If that fails,
    /// the one there goes too, as its token may have been replaced.
    fn keep(&self, entry: &str, session: &SecretString) {
        if self.is_signing_out() {
            return;
        }
        match self.ports.secrets.save(entry, session) {
            Ok(()) => self.uncleared.store(false, Ordering::Relaxed),
            Err(error) => {
                tracing::warn!(%error, "cannot keep the session");
                self.clear(entry);
            }
        }
    }

    /// Empties the secret store. Every tick tries again until that works, as the session there
    /// would go on at the next start.
    pub(super) fn clear(&self, entry: &str) {
        let cleared = self.ports.secrets.clear(entry);
        let again = self.uncleared.swap(cleared.is_err(), Ordering::Relaxed);
        if let Err(error) = cleared
            && !again
        {
            tracing::warn!(%error, "cannot forget the session");
        }
    }

    /// Shows what the session lets the user see: the desk, or the sign-in page. A `new` session
    /// opens the modules and a layout of its own, and nothing of the one before stays.
    pub(super) fn arrange(&self, new: bool) {
        let Ok(user) = self.user() else {
            self.hide_desk();
            // Not on a desk that quits.
            if !self.is_leaving() {
                self.show_screen(Slot::SignIn, Own::Show);
            }
            return;
        };
        if new {
            self.forget_activity();
            self.together_as_set();
            self.open_modules();
            self.open_layout(user, None, None);
        }
        self.ports.host.show_apps(true);
        self.show_modules(true);
        if !new {
            self.hide_screen(Slot::SignIn);
        }
    }

    /// Hides the windows of the desk.
    pub(super) fn hide_desk(&self) {
        self.ports.host.show_apps(false);
        self.show_modules(false);
        self.recheck_keyboard();
        self.end_splash();
    }

    pub(super) fn close_apps(&self) {
        self.end_saves();
        let closing = self.registry().close_all();
        self.close_windows(&closing);
    }

    /// Asks the host to close the windows of `instances`. One that is still opening has no
    /// window yet, and closes once it has.
    pub(super) fn close_windows(&self, instances: &[InstanceId]) {
        for instance in instances {
            let _closing = self.ports.host.close(instance);
        }
    }

    /// Closes the window of `instance`, which has just opened, if its session is over, or its user
    /// lost its app meanwhile.
    pub(super) fn close_if_over(&self, instance: &InstanceId) {
        let over = self.registry().closes(instance);
        if over {
            self.close_windows(core::slice::from_ref(instance));
        }
    }

    /// The broker, held while what it wants is done, so a refresh token is never used after the
    /// one that replaced it. No port it drives calls back. The registry may be taken while it is
    /// held, but not the other way round, and the agent never is.
    pub(super) fn broker(&self) -> Result<MutexGuard<'_, Broker<Reply>>, RuntimeError> {
        self.broker.as_ref().map(lock).ok_or(RuntimeError::NoSignIn)
    }
}

/// Has `audit` record that the session of `user` is now `state`. A session that becomes active
/// is a sign-in, as a locked one needs one, and names its user in the records until sign-out.
fn audit_session(audit: &Auditor, user: Option<&Identity>, state: SessionState) {
    match state {
        SessionState::Active => {
            audit.set_user(user.cloned());
            audit.record(&Audited::SignedIn);
        }
        SessionState::Locked => audit.record(&Audited::SessionLocked),
        SessionState::Expired => audit.record(&Audited::SessionExpired),
        SessionState::SignedOut => {
            audit.record(&Audited::SignedOut);
            audit.set_user(None);
        }
    }
}
