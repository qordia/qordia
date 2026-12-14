//! The team's documents by role, with tokens whose `groups` grant the roles.

use std::fs;

use qordia_types::audit_event_v1::AuditStorage;
use qordia_workspace::{Owner, Place, UserKey};
use tempfile::TempDir;

use super::*;
use crate::desks::Desks;

/// The desk's manifest, whose users have two roles and may have a third.
const MANIFEST: &str = r#"{
    "$schema": "https://qordia.app/schemas/platform-manifest.v1.json",
    "platform": {"id": "trading", "name": "Trading"},
    "auth": {
        "issuer": "https://login.acme.example",
        "clientId": "desk",
        "roles": {
            "grants": {"trader": ["g-traders"], "risk": ["g-risk"], "desk-team": ["g-desk-team"]},
            "admins": ["desk-team"]
        }
    },
    "apps": []
}"#;

/// What [`Desks::read`] makes of `files`, by their paths.
fn read(files: &[(&str, &str)]) -> Result<Desks, String> {
    let folder = TempDir::new().unwrap();
    for (path, text) in files {
        let file = folder.path().join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    Desks::read(folder.path(), ISSUER).map_err(|error| error.to_string())
}

/// The service with the roles of the desk.
fn service() -> Service {
    Service::with(read(&[("trading/qordia.json", MANIFEST)]).unwrap())
}

/// The team's layouts of `owner`.
fn layouts(owner: Owner) -> Place {
    Place {
        owner,
        ..place(&desk(), SyncedKind::Workspace)
    }
}

fn of(role: &str) -> Place {
    layouts(Owner::Role(role.into()))
}

/// All that the user of the token sees. The service goes by the token, not by this key.
fn seen() -> Place {
    layouts(Owner::TeamOf(UserKey::anyone()))
}

fn key(name: &str) -> Key {
    Key::parse(name).unwrap()
}

#[test]
fn a_layout_for_a_role_is_refused_to_who_does_not_have_it() {
    let service = service();
    let [alice, trader, admin] =
        ["alice", "trader", "admin"].map(|name| service.open(service.token(name)).unwrap());
    let (desk_view, morning) = (key("desk"), key("morning"));
    let write = |place, key, n| admin.write(&place, key, &document(n), &Expected::Absent);
    write(layouts(Owner::Team), &desk_view, 1).unwrap();
    write(of("trader"), &desk_view, 2).unwrap();
    write(of("trader"), &morning, 3).unwrap();

    let found = |store: &dyn StateStore, place: &Place, key: &Key| {
        let stored = store.read(place, key).unwrap();
        stored.map(|stored| stored.document)
    };
    assert_eq!(found(&*trader, &seen(), &desk_view), Some(document(2)));
    assert_eq!(found(&*trader, &seen(), &morning), Some(document(3)));
    assert_eq!(found(&*alice, &seen(), &desk_view), Some(document(1)));
    assert_eq!(found(&*alice, &seen(), &morning), None);
    let keys = |store: &dyn StateStore| {
        let page = store.list(&seen(), None).unwrap();
        page.entries.into_iter().map(|(key, _)| key).collect()
    };
    let (theirs, others): (Vec<Key>, Vec<Key>) = (keys(&*trader), keys(&*alice));
    assert_eq!(
        (theirs, others),
        (vec![desk_view, morning], vec![key("desk")])
    );

    for request in [
        "GET team/workspace?role=trader",
        "GET team/workspace/bW9ybmluZw?role=trader",
    ] {
        let refused = service.refusal(request, "accept: *", String::new());
        assert_eq!(refused, "403 permission_denied", "{request}");
    }
    let other = trader.list(&of("risk"), None);
    assert!(matches!(other, Err(StoreError::Denied(_))), "{other:?}");
}

#[test]
fn only_an_admin_of_a_desk_it_knows_writes_for_the_team() {
    let service = service();
    let [alice, trader, admin] =
        ["alice", "trader", "admin"].map(|name| service.open(service.token(name)).unwrap());
    let key = key("k");
    let elsewhere = Place {
        desk: PlatformId::parse("research").unwrap(),
        ..layouts(Owner::Team)
    };
    for (store, place) in [
        (&alice, seen()),
        (&trader, layouts(Owner::Team)),
        (&trader, of("trader")),
        (&admin, of("no-such-role")),
        (&admin, elsewhere),
    ] {
        let refused = store.write(&place, &key, &document(1), &Expected::Absent);
        assert!(matches!(refused, Err(StoreError::Denied(_))), "{place}");
    }
    let etag = admin
        .write(&seen(), &key, &document(1), &Expected::Absent)
        .unwrap();
    let stored = alice.read(&layouts(Owner::Team), &key).unwrap().unwrap();
    assert_eq!(stored.etag, etag, "without a role, for everyone");
    let refused = trader.remove(&layouts(Owner::Team), &key, &etag);
    assert!(matches!(refused, Err(StoreError::Denied(_))));
    admin.remove(&layouts(Owner::Team), &key, &etag).unwrap();
    admin
        .write(&of("risk"), &key, &document(1), &Expected::Absent)
        .unwrap();

    let records = service.records(9);
    let role = |record: &AuditRecord| {
        let storage: Option<&AuditStorage> = record.storage.as_ref();
        storage.and_then(|storage| storage.role.clone())
    };
    let roles: Vec<Option<String>> = records.iter().map(role).collect();
    let wanted = [
        None,
        None,
        Some("trader"),
        Some("no-such-role"),
        None,
        None,
        None,
        None,
        Some("risk"),
    ];
    assert_eq!(roles, wanted.map(|role| role.map(str::to_owned)));
}

#[test]
fn everyone_on_a_desk_hears_of_changes_to_the_teams_documents() {
    let service = service();
    let (_client, changes) = service.watched("alice");
    let admin = service.open(service.token("admin")).unwrap();
    admin
        .write(&of("trader"), &key("k"), &document(1), &Expected::Absent)
        .unwrap();
    changes.recv_timeout(SOON).unwrap();
}

#[test]
fn a_folder_of_desks_is_refused_unless_each_signs_in_at_the_issuer() {
    let elsewhere = MANIFEST.replace("login.acme.example", "login.other.example");
    let no_sign_in = r#"{"platform": {"id": "trading", "name": "Trading"}, "apps": []}"#;
    let one = ("trading/qordia.json", MANIFEST);
    for (files, why) in [
        (
            vec![("trading/qordia.json", &*elsewhere)],
            "do not sign in at",
        ),
        (
            vec![("trading/qordia.json", no_sign_in)],
            "do not sign in at",
        ),
        (vec![("trading/qordia.json", "{}")], "platform"),
        (vec![("trading/other.json", MANIFEST)], "qordia.json"),
        (vec![one, ("copy/qordia.json", MANIFEST)], "two manifests"),
    ] {
        let error = read(&files).err().unwrap();
        assert!(error.contains(why), "{error}");
    }
    // The desk opens it from https, where this path leads back to that host.
    let app = r#"{"appId": "a", "title": "A", "type": "web", "details": {"url": "/a/index.html"}}"#;
    let served = MANIFEST.replace(r#""apps": []"#, &format!(r#""apps": [{app}]"#));
    assert!(read(&[("trading/qordia.json", &served)]).unwrap().any());
    // As Kubernetes mounts them.
    let mounted = [one, ("..data/qordia.json", "{}"), ("README.md", "")];
    assert!(read(&mounted).unwrap().any());
    assert!(!read(&[("README.md", "")]).unwrap().any());
}
