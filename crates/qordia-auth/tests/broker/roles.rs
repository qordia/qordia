//! The roles a desk grants from the provider's ID token.

use core::time::Duration;
use std::collections::BTreeSet;

use qordia_auth::{AccessToken, Action, IdpAnswer, IdpError, Input, Missing};
use qordia_types::session_v1::SessionState;
use secrecy::{ExposeSecret as _, SecretString};
use serde_json::{Value, json};

use crate::support::{Desk, NOW, desk, desk_granting, kept, refreshed, refreshes, revoked};

fn grants() -> Value {
    json!({ "grants": { "trader": ["g1", "Traders"], "risk": ["g2"], "ops": ["g3"] } })
}

/// Signs the user in to `desk` with the ID token changed by `change`, and returns what was kept.
fn signed_in(desk: &mut Desk, change: &Value) -> Option<SecretString> {
    desk.sign_in_with(change, "r1");
    kept(&desk.actions).remove(0)
}

fn roles(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn the_user_gets_each_role_one_of_their_values_grants() {
    for (claims, granted) in [
        (
            json!({ "groups": ["g2", "Traders", "elsewhere"] }),
            &["risk", "trader"][..],
        ),
        // Some providers send one value as a string.
        (json!({ "groups": "g3" }), &["ops"]),
        (json!({ "groups": ["G1", 7] }), &[]),
    ] {
        let mut desk = desk_granting(&grants());
        signed_in(&mut desk, &claims);
        assert_eq!(desk.broker.roles(), Some(&roles(granted)), "{claims}");
        assert_eq!(desk.broker.missing_roles(), None);
    }
    let mut desk = desk_granting(&json!({ "claim": "roles", "grants": { "ops": ["Ops.Write"] } }));
    signed_in(
        &mut desk,
        &json!({ "roles": ["Ops.Write"], "groups": ["g1"] }),
    );
    assert_eq!(desk.broker.roles(), Some(&roles(&["ops"])));
}

#[test]
fn a_claim_that_is_missing_or_sent_elsewhere_grants_nothing_and_says_why() {
    // As Entra ID sends for a user in more than 200 groups.
    let elsewhere = json!({
        "_claim_names": { "groups": "src1" },
        "_claim_sources": { "src1": { "endpoint": "https://graph.example/getMemberObjects" } },
    });
    for (claims, missing) in [
        (json!({}), Missing::Absent),
        (elsewhere, Missing::Elsewhere),
    ] {
        let mut desk = desk_granting(&grants());
        signed_in(&mut desk, &claims);
        assert_eq!(desk.broker.state(), SessionState::Active);
        assert_eq!(desk.broker.roles(), Some(&BTreeSet::new()));
        assert_eq!(desk.broker.missing_roles(), Some(missing));
    }
}

#[test]
fn a_kept_session_keeps_its_roles_while_the_desk_grants_the_same() {
    let mut first = desk_granting(&grants());
    let stored = signed_in(&mut first, &json!({ "groups": ["g1", "g3"] }));
    // Each by where it is among the desk's roles: ops, risk, trader.
    let session: Value = serde_json::from_str(stored.as_ref().unwrap().expose_secret()).unwrap();
    assert_eq!(session["roles"], json!([0, 2]));

    let mut second = desk_granting(&grants());
    second.give(Input::Start(stored.clone()));
    assert_eq!(second.broker.state(), SessionState::Active);
    assert_eq!(second.broker.roles(), Some(&roles(&["ops", "trader"])));
    assert_eq!(second.broker.missing_roles(), None);

    let mut more = grants();
    more["grants"]["trader"] = json!(["g1", "Traders", "g4"]);
    let other_claim = json!({ "claim": "roles", "grants": grants()["grants"] });
    for changed in [more, other_claim] {
        let mut third = desk_granting(&changed);
        third.give(Input::Start(stored.clone()));
        assert_eq!(third.broker.state(), SessionState::SignedOut, "{changed}");
        assert_eq!(revoked(&third.actions), ["r1"]);
    }
}

#[test]
fn a_session_kept_by_a_desk_without_roles_goes_on_there_only() {
    // As a desk that grants no roles kept it: its fingerprint is the hash of its scopes alone.
    let kept = json!({
        "user": { "id": "alice" }, "since": NOW.as_millis(), "heard": NOW.as_millis(),
        "scopes": "hkPMNGoqBNaMTrZZfUnNrBI4Y8RmlRcsVMvSb1R9YkY", "refresh": "r1",
    });
    let mut desk = desk(&json!({}));
    desk.give(Input::Start(Some(kept.to_string().into())));
    assert_eq!(desk.broker.state(), SessionState::Active);
    assert_eq!(desk.broker.roles(), Some(&BTreeSet::new()));
    // A desk that now grants roles signs the user in again, to work them out.
    let mut granting = desk_granting(&grants());
    granting.give(Input::Start(Some(kept.to_string().into())));
    assert_eq!(granting.broker.state(), SessionState::SignedOut);
}

/// The provider answers the next refresh of `desk` with an ID token changed by `change`, or with none.
/// Returns what the desk does.
fn refresh(desk: &mut Desk, change: Option<&Value>) -> Vec<Action<u32>> {
    desk.take();
    desk.pass(Duration::from_hours(12));
    answer(desk, change)
}

/// As [`refresh`], for the refresh that `desk` has just sent.
fn answer(desk: &mut Desk, change: Option<&Value>) -> Vec<Action<u32>> {
    let (id, ..) = desk.sent_refresh();
    let claims = change.map(|change| Ok(Box::new(desk.claims_with("", change))));
    let answer = IdpAnswer::Refreshed {
        access: AccessToken::new("a1".to_owned()),
        lasts: None,
        refresh: None,
        claims,
    };
    desk.report(id, Ok(answer));
    desk.take()
}

#[test]
fn a_refresh_works_the_roles_out_again() {
    let mut desk = desk_granting(&grants());
    signed_in(&mut desk, &json!({ "groups": ["g1"] }));
    let moved = kept(&refresh(
        &mut desk,
        Some(&json!({ "groups": ["g2", "g3"] })),
    ));
    assert_eq!(desk.broker.roles(), Some(&roles(&["ops", "risk"])));
    // The next start has them too.
    let [Some(session)] = &moved[..] else {
        panic!("{moved:?}")
    };
    let session: Value = serde_json::from_str(session.expose_secret()).unwrap();
    assert_eq!(session["roles"], json!([0, 1]));

    assert_eq!(
        refresh(&mut desk, Some(&json!({ "groups": ["g2", "g3"] }))).len(),
        0
    );
    // A token without the claim grants nothing, but no token says nothing.
    assert_eq!(refresh(&mut desk, None).len(), 0);
    assert_eq!(desk.broker.roles(), Some(&roles(&["ops", "risk"])));
    refresh(&mut desk, Some(&json!({})));
    assert_eq!(desk.broker.roles(), Some(&BTreeSet::new()));
    assert_eq!(desk.broker.missing_roles(), Some(Missing::Absent));
}

/// A provider may send the claim only with a scope that an app does not ask for.
#[test]
fn an_apps_token_takes_no_role_by_lacking_the_claim() {
    let mut desk = desk_granting(&grants());
    signed_in(&mut desk, &json!({ "groups": ["g1"] }));
    desk.take();
    desk.ask("openid", 1);
    answer(&mut desk, Some(&json!({})));
    assert_eq!(desk.broker.roles(), Some(&roles(&["trader"])));
    assert_eq!(desk.broker.missing_roles(), None);

    desk.ask("trades", 2);
    answer(&mut desk, Some(&json!({ "groups": ["g2"] })));
    assert_eq!(desk.broker.roles(), Some(&roles(&["risk"])));
}

/// It is good for all that the desk signs in with, so no app may have it.
#[test]
fn no_app_gets_the_token_that_comes_with_the_roles() {
    let mut desk = desk_granting(&grants());
    signed_in(&mut desk, &json!({ "groups": ["g1"] }));
    desk.take();
    desk.wait(Duration::from_mins(25));
    let (id, _, scopes) = desk.sent_refresh();
    assert_eq!(scopes, "offline_access openid trades");
    desk.ask("openid", 1);
    desk.report(id, Ok(refreshed("wide", None)));
    let (id, scopes) = refreshes(&desk.actions).remove(0);
    assert_eq!(scopes, "offline_access openid");
    assert_eq!(desk.replies(), []);
    desk.report(id, Ok(refreshed("a1", None)));
    assert_eq!(desk.replies(), [(1, Ok(Some("a1".to_owned())))]);
}

/// The refresh of `desk` for the roles comes back as `refused`, and the next one, for the session alone,
/// with an ID token without the claim. Returns what the desk does about the first.
fn refuse_roles(desk: &mut Desk, refused: IdpError) -> Vec<Action<u32>> {
    desk.take();
    desk.wait(Duration::from_mins(25));
    let (id, ..) = desk.sent_refresh();
    desk.report(id, Err(refused));
    let done = desk.take();
    let (id, scopes) = refreshes(&done).remove(0);
    assert_eq!(scopes, "offline_access openid");
    let mut refreshed = refreshed("a1", None);
    if let IdpAnswer::Refreshed { claims, .. } = &mut refreshed {
        *claims = Some(Ok(Box::new(desk.claims_with("", &json!({})))));
    }
    desk.report(id, Ok(refreshed));
    assert_eq!(desk.broker.state(), SessionState::Active);
    done
}

/// Such as when one of the APIs the desk signs in for wants a second factor.
#[test]
fn only_the_answer_about_the_session_alone_ends_it() {
    let ended = IdpError::Ended("show a second factor".to_owned());
    let mut desk = desk_granting(&grants());
    signed_in(&mut desk, &json!({ "groups": ["g1"] }));
    let done = refuse_roles(&mut desk, ended.clone());
    assert!(matches!(done[..], [Action::KeepRoles(_), Action::Send(..)]));
    assert_eq!(desk.broker.roles(), Some(&roles(&["trader"])));

    desk.take();
    desk.wait(Duration::from_mins(25));
    for _ in 0..2 {
        assert_eq!(desk.broker.state(), SessionState::Active);
        let (id, _) = refreshes(&desk.take()).remove(0);
        desk.report(id, Err(ended.clone()));
    }
    assert_eq!(desk.broker.state(), SessionState::Expired);
}

/// Such as Entra ID, when the desk signs in for two APIs.
#[test]
fn a_provider_that_does_not_give_all_at_once_can_still_take_a_role_away() {
    let mut desk = desk_granting(&grants());
    signed_in(&mut desk, &json!({ "groups": ["g1"] }));
    refuse_roles(&mut desk, IdpError::Refused("one API only".to_owned()));
    assert_eq!(desk.broker.roles(), Some(&BTreeSet::new()));
}

#[test]
fn a_refresh_grants_nothing_by_a_token_for_someone_else() {
    let mut desk = desk_granting(&grants());
    signed_in(&mut desk, &json!({ "groups": ["g1"] }));
    let hour = 3600;
    let now = desk.now.as_millis() / 1000;
    for wrong in [
        json!({ "sub": "bob" }),
        json!({ "iss": "https://login.other.example" }),
        json!({ "aud": "another-desk" }),
        json!({ "aud": ["desk", "another-desk"] }),
        json!({ "azp": "another-desk" }),
        json!({ "exp": now - hour }),
        json!({ "iat": now + 1000 * hour }),
    ] {
        let mut token = wrong.clone();
        token["groups"] = json!(["g3"]);
        let done = refresh(&mut desk, Some(&token));
        assert!(
            matches!(done[..], [Action::KeepRoles(_)]),
            "{wrong} {done:?}"
        );
        assert_eq!(desk.broker.roles(), Some(&roles(&["trader"])), "{wrong}");
        assert_eq!(desk.broker.state(), SessionState::Active);
    }
}
