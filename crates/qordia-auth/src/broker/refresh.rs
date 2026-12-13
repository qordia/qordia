//! Refreshing: access tokens, signs of life, and the user's roles as they are now.

use std::collections::BTreeSet;

use qordia_core::Timestamp;

use super::{Action, Broker, UNASKED};
use crate::claims::Claims;
use crate::ports::{IdpAnswer, IdpError, IdpRequest};
use crate::scopes::{AppScopes, joined};
use crate::session::{Active, Exchange, Live, Refreshing, Session, Why};

impl<W> Broker<W> {
    /// Asks the provider for a sign of life when it is time, or else for the token someone waits
    /// for.
    pub(super) fn go_on(&mut self, mut active: Active, now: Timestamp) -> Session {
        let scopes = if now >= active.live.due {
            // Whatever the answer, so that an app's calls cannot put off the next.
            active.live.due = now.saturating_add(self.keep_alive());
            Some(AppScopes(BTreeSet::new()))
        } else {
            self.waiting.first().map(|(scopes, _)| scopes.clone())
        };
        let Some(scopes) = scopes else {
            return Session::Active(active);
        };
        let token = active.live.refresh.clone();
        let id = self.send(IdpRequest::Refresh {
            token,
            scopes: joined(&scopes.0),
        });
        Session::Refreshing(active.refresh(Exchange {
            id,
            scopes,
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
        let (mut active, Exchange { scopes, .. }) = it.done();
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
                    claims.is_some_and(|claims| self.regrant(&mut active.live, claims, now));
                active.live.heard = now;
                self.failing_since = None;
                if rotated || regranted || self.auth.offline.is_some() {
                    self.save(&active.live);
                }
                self.settle(|waits| *waits == scopes, &Ok(Some(access.clone())));
                active.live.tokens.put(scopes, access, lasts, now);
                return self.go_on(active, now);
            }
            Ok(_) => IdpError::Invalid(UNASKED.to_owned()),
            Err(IdpError::Ended(_)) if scopes.0.is_empty() => {
                return Session::Locked(self.end(active.lock(Why::Expired)));
            }
            // Perhaps one API wants more of the user, so ask about the session itself.
            Err(error @ IdpError::Ended(_)) => {
                active.live.due = now;
                error
            }
            Err(error) => error,
        };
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
            if scopes.0.is_empty() && self.cut_off(&active.live, since, now) {
                return Session::Locked(self.end(active.lock(Why::Expired)));
            }
        } else {
            self.failing_since = None;
        }
        let down = matches!(error, IdpError::Unreachable(_));
        self.settle(|waits| down || *waits == scopes, &Err(error.into()));
        self.go_on(active, now)
    }

    /// Works out the roles of `live` again from the `claims` of a refresh's ID token, so a user moved
    /// between groups need not sign in again. Whether they changed. A token that is not for this user
    /// and desk, or not good at `now`, changes nothing.
    fn regrant(
        &mut self,
        live: &mut Live,
        claims: Result<Box<Claims>, IdpError>,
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
