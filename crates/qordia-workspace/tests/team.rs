//! The team's documents by role: what a member of a desk sees and may change.
#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use qordia_core::{Limit, Timestamp};
use qordia_types::workspace_v2::WorkspaceSnapshot;
use qordia_workspace::fakes::{MemoryStore, document, place};
use qordia_workspace::{
    Etag, Expected, Key, Member, Owner, Place, PlatformId, StateStore, StoreError, SyncedKind,
    TeamWorkspace, UserKey, list_first, read_first,
};

/// The team's layouts of `owner`.
fn layouts(owner: Owner) -> Place {
    let desk = PlatformId::parse("trading").unwrap();
    Place {
        owner,
        ..place(&desk, SyncedKind::Workspace)
    }
}

fn everyone() -> Place {
    layouts(Owner::Team)
}

fn role(name: &str) -> Place {
    layouts(Owner::Role(name.into()))
}

/// All that alice sees.
fn seen() -> Place {
    layouts(Owner::TeamOf(UserKey::anyone()))
}

/// Who has `roles` on a desk that grants two.
fn member(roles: &[&str], admin: bool) -> Member {
    let set = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
    Member {
        roles: set(roles),
        manages: admin.then(|| set(&["risk", "trader"])),
    }
}

#[test]
fn a_member_reads_what_is_for_everyone_and_for_their_roles() {
    let (trader, admin) = (member(&["trader"], false), member(&[], true));
    for who in [&trader, &admin] {
        assert_eq!(who.reads(everyone()), Ok(vec![everyone()]));
        assert_eq!(who.reads(role("trader")), Ok(vec![role("trader")]));
        assert_eq!(who.reads(role("dba")), Err(StoreError::OtherRole));
    }
    assert_eq!(trader.reads(role("risk")), Err(StoreError::OtherRole));
    assert_eq!(admin.reads(role("risk")), Ok(vec![role("risk")]));

    let both = member(&["trader", "risk"], false);
    let best_first = vec![role("risk"), role("trader"), everyone()];
    assert_eq!(both.reads(seen()), Ok(best_first));
    assert_eq!(admin.reads(seen()), Ok(vec![everyone()]), "an admin's own");
    let own = layouts(Owner::User(UserKey::anyone()));
    assert_eq!(Member::default().reads(own.clone()), Ok(vec![own]));
}

#[test]
fn only_an_admin_changes_the_teams_documents() {
    let (trader, admin) = (member(&["trader"], false), member(&[], true));
    for place in [everyone(), seen(), role("trader"), role("dba")] {
        assert_eq!(trader.writes(place), Err(StoreError::ReadOnly));
    }
    assert_eq!(admin.writes(everyone()), Ok(everyone()));
    assert_eq!(admin.writes(seen()), Ok(everyone()));
    assert_eq!(admin.writes(role("risk")), Ok(role("risk")));
    assert_eq!(admin.writes(role("dba")), Err(StoreError::OtherRole));
    let own = layouts(Owner::User(UserKey::anyone()));
    assert_eq!(trader.writes(own.clone()), Ok(own));
}

/// Every `step`th number from `first`, `count` times.
fn numbers() -> impl Strategy<Value = BTreeSet<usize>> {
    (0usize..400, 1usize..4, 0usize..600)
        .prop_map(|(first, step, count)| (first..).step_by(step).take(count).collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Page by page, a list has each key of any place once, in order, with the etag of the first
    /// place that has it, which is also the document that is read.
    #[test]
    fn a_list_of_places_is_what_each_key_reads(
        kept in prop::collection::vec(numbers(), 1..4),
    ) {
        let store = MemoryStore::new();
        let places = [role("risk"), role("trader"), everyone()];
        let places = &places[..kept.len()];
        let mut expected: BTreeMap<Key, Etag> = BTreeMap::new();
        for (place, numbers) in places.iter().zip(&kept) {
            for n in numbers {
                let key = Key::parse(&format!("k{n:04}")).unwrap();
                let etag = store.write(place, &key, &document(1), &Expected::Absent).unwrap();
                expected.entry(key).or_insert(etag);
            }
        }
        let mut listed = Vec::new();
        let mut after = None;
        for _ in 0..=expected.len() {
            let page = list_first(&store, places, after.as_ref()).unwrap();
            prop_assert!(page.entries.len() <= Limit::DocumentsPerPage.max());
            prop_assert!(page.next.is_none() || !page.entries.is_empty());
            listed.extend(page.entries);
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        prop_assert!(after.is_none(), "the list has no end");
        let wanted: Vec<(Key, Etag)> = expected.into_iter().collect();
        prop_assert_eq!(&listed, &wanted);
        for (key, etag) in listed.iter().step_by(97) {
            let read = read_first(&store, places, key).unwrap().unwrap();
            prop_assert_eq!(&read.etag, etag);
        }
        let missing = Key::parse("missing").unwrap();
        prop_assert_eq!(read_first(&store, places, &missing), Ok(None));
    }
}

#[test]
fn a_teams_workspace_is_published_over_the_one_there_and_taken_back() {
    let store = MemoryStore::new();
    let desk = PlatformId::parse("trading").unwrap();
    let name = Key::parse("Morning").unwrap();
    let workspace = |role| TeamWorkspace {
        desk: &desk,
        role,
        name: &name,
    };
    let publish = |role| {
        let snapshot = WorkspaceSnapshot {
            schema_version: 2,
            windows: Vec::new(),
            snapped: Vec::new(),
            tabs: Vec::new(),
            channels: Vec::new(),
        };
        workspace(role).publish(&store, snapshot, "a", Timestamp::EPOCH)
    };
    let saved_at = |place: &Place| {
        let stored = store.read(place, &name).unwrap();
        stored.map(|stored| stored.document.revision.at)
    };
    publish(None).unwrap();
    let first = saved_at(&everyone());
    publish(None).unwrap();
    assert!(first.is_some() && saved_at(&everyone()) > first);
    publish(Some("trader")).unwrap();
    assert_eq!(saved_at(&role("trader")), first);

    workspace(None).unpublish(&store).unwrap();
    workspace(None).unpublish(&store).unwrap();
    assert_eq!(saved_at(&everyone()), None);
    assert_eq!(saved_at(&role("trader")), first, "the role's stays");
}
