//! Refreshing: access tokens, signs of life, and the user's roles as they are now.

use std::collections::BTreeSet;

use qordia_core::Timestamp;

use super::{Action, Broker, UNASKED};
use crate::claims::Claims;
use crate::ports::{IdpAnswer, IdpError, IdpRequest};
use crate::roles::Missing;
use crate::scopes::{AppScopes, joined};
use crate::session::{Active, Exchange, Live, Refreshing, Session, Why};

/// What to ask for to hear only whether the session still stands.
const fn session_alone() -> AppScopes {
    AppScopes(BTreeSet::new())
}

impl<W> Broker<W> {
    /// Asks the provider for a sign of life when it is time, with the user's roles if the desk has
    /// any, or else for the token someone waits for.
    pub(super) fn go_on(&mut self, mut active: Active, now: Timestamp) -> Session {
        if now >= active.live.due {
            // Whatever the answer, so that an app's calls cannot put off the next.
            active.live.due = now.saturating_add(self.keep_alive());
            let alone = self.auth.roles.is_none().then(session_alone);
            return self.refresh(active, alone, true, now);
        }
        match self.waiting.first() {
            Some((scopes, _)) => {
                let scopes = scopes.clone();
                self.refresh(active, Some(scopes), false, now)
            }
            None => Session::Active(active),
        }
    }

    /// Sends the [`Exchange`] for `scopes`.
    fn refresh(
        &mut self,
        active: Active,
        scopes: Option<AppScopes>,
        whole: bool,
        now: Timestamp,
    ) -> Session {
        let asked = scopes
            .as_ref()
            .map_or(&self.auth.scopes, |scopes| &scopes.0);
        let request = IdpRequest::Refresh {
            token: active.live.refresh.clone(),
            scopes: joined(asked),
        };
        let id = self.send(request);
        Session::Refreshing(active.refresh(Exchange {
            id,
            scopes,
            whole,
            since: now,
        }))
    }

    /// The provider answered a refresh, or could not.
    pub(super) fn refreshed(
        &mut self,
        it: Refreshing,
        answer: Result<IdpAnswer, IdpError>,
        now: Timestamp,
    ) -> Session {
        let (mut active, Exchange { scopes, whole, .. }) = it.done();
        let error = match answer {
            Ok(IdpAnswer::Refreshed {
                access,
                lasts,
                refresh,
                claims,
            }) => {
                // Kept before anyone gets a token, as the old one may be good no more. Under an
                // offline grace, kept each time, so that a desk started offline counts from now.
                let rotated = refresh.is_some();
                if let Some(refresh) = refresh {
                    active.live.refresh = refresh;
                }
                let regranted =
                    claims.is_some_and(|claims| self.regrant(&mut active.live, claims, whole, now));
                active.live.heard = now;
                self.failing_since = None;
                if rotated || regranted || self.auth.offline.is_some() {
                    self.save(&active.live);
                }
                if let Some(scopes) = scopes {
                    self.settle(|waits| *waits == scopes, &Ok(Some(access.clone())));
                    active.live.tokens.put(scopes, access, lasts, now);
                }
                return self.go_on(active, now);
            }
            Ok(_) => IdpError::Invalid(UNASKED.to_owned()),
            Err(error) => error,
        };
        self.failed(active, scopes.as_ref(), error, now)
    }

    /// No token came for `scopes`, as [`Exchange`] has them.
    fn failed(
        &mut self,
        mut active: Active,
        scopes: Option<&AppScopes>,
        error: IdpError,
        now: Timestamp,
    ) -> Session {
        let ended = matches!(error, IdpError::Ended(_));
        if ended && scopes == Some(&session_alone()) {
            return Session::Locked(self.end(active.lock(Why::Expired)));
        }
        // A provider that refuses or ends a token has answered. One out of reach, or an answer it
        // cannot have sent, as a captive portal's page, has not: then the session itself is asked
        // about again, however often apps call, and only its answer may end it.
        let offline = matches!(error, IdpError::Unreachable(_) | IdpError::Invalid(_));
        if offline {
            let since = *self.failing_since.get_or_insert(now);
            active.live.due = active
                .live
                .due
                .min(self.ask_again(&active.live, since, now));
            if scopes.is_none_or(|scopes| scopes.0.is_empty())
                && self.cut_off(&active.live, since, now)
            {
                return Session::Locked(self.end(active.lock(Why::Expired)));
            }
        } else {
            self.failing_since = None;
        }
        let down = matches!(error, IdpError::Unreachable(_));
        // A provider may not give all at once, as for two APIs. Then it says with less who the user is.
        let too_much = scopes.is_none() && matches!(error, IdpError::Refused(_));
        if scopes.is_none() && !down && !too_much {
            self.actions.push(Action::KeepRoles(error.clone()));
        }
        self.settle(|waits| down || Some(waits) == scopes, &Err(error.into()));
        if ended || too_much {
            // Perhaps one API wants more of the user, so ask about the session itself.
            self.refresh(active, Some(session_alone()), too_much, now)
        } else {
            self.go_on(active, now)
        }
    }

    /// Works out the roles of `live` again from the `claims` of a refresh's ID token, so a user moved
    /// between groups need not sign in again. Whether they changed. A token that is not for this user
    /// and desk, or not good at `now`, changes nothing. One without the claim takes the roles away only
    /// if the refresh was for the `whole` of what the provider gives: it may send the claim with a scope
    /// that the token of an app does without.
    fn regrant(
        &mut self,
        live: &mut Live,
        claims: Result<Box<Claims>, IdpError>,
        whole: bool,
        now: Timestamp,
    ) -> bool {
        let Some(roles) = &self.auth.roles else {
            return false;
        };
        let renewed = claims.and_then(|claims| {
            claims.renews(&self.auth, &live.user.id, now)?;
            Ok(claims.granted(roles))
        });
        let granted = match renewed {
            Ok(Err(Missing::Absent)) if !whole => return false,
            Ok(granted) => granted,
            Err(error) => {
                self.actions.push(Action::KeepRoles(error));
                return false;
            }
        };
        live.missing = granted.as_ref().err().copied();
        let before = core::mem::replace(&mut live.roles, granted.unwrap_or_default());
        before != live.roles
    }
}
