//! Who is a tab of which frame, and what the groups make of it.

use proptest::prelude::*;

use super::*;
use crate::arrangement::Places;
use crate::arrangement::tests::{MAX_OPS, groups, id, of, places};

/// An arrangement with windows 1, 2 and 3 in one frame, 3 in front.
fn three() -> Arrangement {
    let mut arrangement = Arrangement::default();
    arrangement.tab(&id(2), &id(1), None).unwrap();
    arrangement.tab(&id(3), &id(1), None).unwrap();
    arrangement
}

/// The windows of the frame of window `n`, and the one in front.
fn frame(arrangement: &Arrangement, n: u64) -> (Vec<InstanceId>, InstanceId) {
    let tabs = arrangement.tabs(&id(n)).unwrap();
    (tabs.windows().to_vec(), tabs.shown().clone())
}

fn has(windows: &[u64], shown: u64) -> (Vec<InstanceId>, InstanceId) {
    (windows.iter().map(|n| id(*n)).collect(), id(shown))
}

fn ids(windows: impl IntoIterator<Item = u64>) -> BTreeSet<InstanceId> {
    windows.into_iter().map(id).collect()
}

#[test]
fn a_window_becomes_a_tab_in_front_at_the_place_asked_for() {
    let mut arrangement = three();
    assert_eq!(frame(&arrangement, 1), has(&[1, 2, 3], 3));
    arrangement.tab(&id(4), &id(3), Some(1)).unwrap();
    assert_eq!(frame(&arrangement, 1), has(&[1, 4, 2, 3], 4));
    // Within its frame it changes place, also past the end.
    arrangement.tab(&id(1), &id(2), Some(2)).unwrap();
    assert_eq!(frame(&arrangement, 1), has(&[4, 2, 1, 3], 1));
    arrangement.tab(&id(4), &id(4), Some(99)).unwrap();
    assert_eq!(frame(&arrangement, 1), has(&[2, 1, 3, 4], 4));
    // One of another frame leaves that, which ends with its last but one.
    arrangement.tab(&id(6), &id(5), None).unwrap();
    arrangement.tab(&id(6), &id(1), Some(0)).unwrap();
    assert_eq!(frame(&arrangement, 6), has(&[6, 2, 1, 3, 4], 6));
    assert_eq!(arrangement.frames().len(), 1);
    // Nor is a window by itself a frame.
    arrangement.tab(&id(5), &id(5), None).unwrap();
    assert_eq!(arrangement.tabs(&id(5)), None);
}

#[test]
fn a_frame_goes_into_another_with_all_its_tabs() {
    let mut arrangement = three();
    arrangement.show(&id(2));
    arrangement.move_to(&id(1), &id(6));
    arrangement.tab(&id(5), &id(4), None).unwrap();
    arrangement.merge(&id(3), &id(5), Some(1)).unwrap();
    let merged = has(&[4, 1, 2, 3, 5], 2);
    assert_eq!(frame(&arrangement, 4), merged);
    assert_eq!(arrangement.frames().len(), 1);
    assert_eq!(groups(&arrangement), of(&[]), "it has left its group");
    arrangement.merge(&id(1), &id(5), Some(0)).unwrap();
    assert_eq!(frame(&arrangement, 4), merged, "it is there");
    arrangement.merge(&id(4), &id(7), None).unwrap();
    assert_eq!(frame(&arrangement, 7), has(&[7, 4, 1, 2, 3, 5], 2));

    let room = u64::try_from(Limit::TabsPerFrame.max()).unwrap() - 6;
    let most: Vec<InstanceId> = (100..=100 + room).map(id).collect();
    arrangement.share(&most, None);
    let before = arrangement.clone();
    assert!(arrangement.check_room(&id(7), &id(100)).is_err());
    assert!(arrangement.merge(&id(7), &id(100), None).is_err());
    assert_eq!(arrangement, before);
    arrangement.untab(&id(100));
    assert_eq!(arrangement.check_room(&id(7), &id(101)), Ok(()));
    arrangement.merge(&id(7), &id(101), None).unwrap();
}

#[test]
fn the_next_tab_comes_to_the_front_as_the_one_there_leaves() {
    let mut arrangement = three();
    arrangement.show(&id(2));
    arrangement.untab(&id(1));
    assert_eq!(frame(&arrangement, 2), has(&[2, 3], 2));
    arrangement.untab(&id(2));
    assert_eq!(arrangement.frames(), []);

    let mut arrangement = three();
    arrangement.show(&id(1));
    arrangement.remove(&id(1));
    assert_eq!(frame(&arrangement, 3), has(&[2, 3], 2));
    let mut arrangement = three();
    arrangement.remove(&id(3));
    assert_eq!(frame(&arrangement, 1), has(&[1, 2], 2));
    // A window that is no tab is in front of its own frame.
    arrangement.show(&id(9));
    arrangement.untab(&id(9));
    assert_eq!(arrangement.front(&id(9)), &id(9));
    assert_eq!(arrangement.front(&id(1)), &id(2));
}

#[test]
fn a_frame_is_one_window_of_its_group_whichever_tab_is_named_or_in_front() {
    let mut arrangement = three();
    arrangement.move_to(&id(2), &id(5));
    arrangement.move_to(&id(6), &id(3));
    assert_eq!(groups(&arrangement), of(&[&[1, 5, 6]]));
    arrangement.show(&id(1));
    arrangement.show(&id(2));
    assert_eq!(groups(&arrangement), of(&[&[1, 5, 6]]));
    arrangement.scale_by(&id(3));
    assert_eq!(arrangement.scaled_by(&id(5)), &id(1));
    assert_eq!(arrangement.scaled_by(&id(2)), &id(1));
    let beside: Vec<_> = arrangement.beside(&id(5)).cloned().collect();
    assert_eq!(beside, [1, 2, 3, 6].map(id));
    assert!(arrangement.beside(&id(2)).eq(&[5, 6].map(id)));

    // The group knows it by another once that one has left, and the frame stays in the group.
    arrangement.untab(&id(1));
    assert_eq!(groups(&arrangement), of(&[&[2, 5, 6]]));
    assert_eq!(arrangement.scaled_by(&id(5)), &id(2));
    assert_eq!(arrangement.others(&id(1)).count(), 0);
    arrangement.remove(&id(2));
    assert_eq!(groups(&arrangement), of(&[&[3, 5, 6]]));
    assert_eq!(arrangement.frames(), []);
    arrangement.remove(&id(3));
    assert_eq!(groups(&arrangement), of(&[&[5, 6]]));
}

#[test]
fn a_frame_leaves_and_joins_groups_as_one() {
    let mut arrangement = three();
    arrangement.join([3, 5, 2].map(id));
    assert_eq!(groups(&arrangement), of(&[&[1, 5]]));
    arrangement.leave(&id(2));
    assert_eq!(groups(&arrangement), of(&[]));
    assert_eq!(frame(&arrangement, 1), has(&[1, 2, 3], 3));
    let now = places(&[(1, 0, 0), (5, 200, 0)]);
    arrangement.join_touched(&id(3), &now, &[]);
    assert_eq!(groups(&arrangement), of(&[&[1, 5]]));
    // A window that becomes a tab leaves its group for that of the frame.
    arrangement.tab(&id(5), &id(2), None).unwrap();
    assert_eq!(groups(&arrangement), of(&[]));
}

#[test]
fn windows_hear_of_who_is_beside_them_and_shares_their_frame_and_of_the_front() {
    let mut arrangement = three();
    arrangement.move_to(&id(5), &id(1));
    let before = arrangement.clone();
    arrangement.show(&id(1));
    assert_eq!(arrangement.changed_from(&before), ids([]));
    assert_eq!(arrangement.turned_from(&before), ids([1, 3]));
    // A new order is told to those in the frame alone.
    arrangement.tab(&id(1), &id(1), None).unwrap();
    assert_eq!(arrangement.changed_from(&before), ids([1, 2, 3]));
    let before = arrangement.clone();
    arrangement.untab(&id(3));
    assert_eq!(arrangement.changed_from(&before), ids([1, 2, 3, 5]));
    assert_eq!(arrangement.turned_from(&before), ids([3]));
    let before = arrangement.clone();
    arrangement.unshare();
    assert_eq!(arrangement.turned_from(&before), ids([2]));
    assert_eq!(arrangement.frames(), []);
}

#[test]
fn a_frame_holds_only_so_many_tabs() {
    let most = u64::try_from(Limit::TabsPerFrame.max()).unwrap();
    let mut arrangement = Arrangement::default();
    for n in 2..=most {
        arrangement.tab(&id(n), &id(1), None).unwrap();
    }
    arrangement.move_to(&id(100), &id(101));
    let before = arrangement.clone();
    let refused = arrangement.tab(&id(100), &id(1), None);
    assert!(matches!(refused, Err(CoreError::LimitExceeded { .. })));
    assert_eq!(arrangement, before);
    // One that is there already takes no more room.
    arrangement.tab(&id(5), &id(1), Some(0)).unwrap();

    // Nor does a layout give it more, or name one twice.
    let mut arrangement = Arrangement::default();
    let windows: Vec<InstanceId> = (1..=most + 1).map(id).collect();
    arrangement.share(&windows, Some(&id(2)));
    let tabs = arrangement.tabs(&id(1)).unwrap();
    assert_eq!(tabs.windows().len(), Limit::TabsPerFrame.max());
    assert_eq!(tabs.shown(), &id(2));
    assert_eq!(arrangement.tabs(&id(most + 1)), None);
    let mut arrangement = Arrangement::default();
    arrangement.share(&[1, 2, 1, 2].map(id), Some(&id(9)));
    assert_eq!(frame(&arrangement, 1), has(&[1, 2], 1));
    arrangement.share(&[], None);
    arrangement.share(&[id(9)], None);
    assert_eq!(arrangement.frames().len(), 1);
}

#[derive(Clone, Debug)]
enum Op {
    Tab(u64, u64, Option<usize>),
    Untab(u64),
    Show(u64),
    Close(u64),
    Snap(u64, u64),
    Leave(u64),
    Drop(u64),
    Join(Vec<u64>),
}

fn op() -> impl Strategy<Value = Op> {
    let window = || 0_u64..45;
    prop_oneof![
        4 => (window(), window(), prop::option::of(0_usize..50))
            .prop_map(|(n, onto, index)| Op::Tab(n, onto, index)),
        1 => window().prop_map(Op::Untab),
        1 => window().prop_map(Op::Show),
        1 => window().prop_map(Op::Close),
        3 => (window(), window()).prop_map(|(n, to)| Op::Snap(n, to)),
        1 => window().prop_map(Op::Leave),
        1 => window().prop_map(Op::Drop),
        1 => prop::collection::vec(window(), 0..10).prop_map(Op::Join),
    ]
}

/// Every window in a row, each touching the next, by the ones the groups know.
fn row(arrangement: &Arrangement) -> Places {
    let at = |n: i32| (u64::try_from(n).unwrap(), n * 200, 0);
    let mut row = places(&(0..45).map(at).collect::<Vec<_>>());
    row.retain(|instance, _| arrangement.known_as(instance) == instance);
    row
}

proptest! {
    #[test]
    fn each_window_has_one_frame_and_each_frame_one_group(
        ops in prop::collection::vec(op(), 0..MAX_OPS),
    ) {
        let mut arrangement = Arrangement::default();
        for op in ops {
            match op {
                Op::Tab(n, onto, index) => {
                    let asked = arrangement.tab(&id(n), &id(onto), index);
                    prop_assert_eq!(asked.is_ok() && n != onto, {
                        let tabs = arrangement.tabs(&id(onto));
                        n != onto && tabs.is_some_and(|tabs| tabs.shown() == &id(n))
                    });
                }
                Op::Untab(n) => {
                    arrangement.untab(&id(n));
                    prop_assert!(arrangement.tabs(&id(n)).is_none());
                }
                Op::Show(n) => arrangement.show(&id(n)),
                Op::Close(n) => {
                    arrangement.remove(&id(n));
                    prop_assert!(arrangement.beside(&id(n)).next().is_none());
                }
                Op::Snap(n, to) => arrangement.move_to(&id(n), &id(to)),
                Op::Leave(n) => arrangement.leave(&id(n)),
                Op::Drop(n) => arrangement.join_touched(&id(n), &row(&arrangement.clone()), &[]),
                Op::Join(windows) => arrangement.join(windows.into_iter().map(id)),
            }
            let mut found = BTreeSet::new();
            for tabs in arrangement.frames() {
                prop_assert!((2..=Limit::TabsPerFrame.max()).contains(&tabs.windows().len()));
                prop_assert!(tabs.windows().iter().all(|one| found.insert(one.clone())));
                prop_assert!(tabs.windows().contains(tabs.shown()));
                prop_assert!(tabs.windows().contains(&tabs.known_as));
            }
            let mut found = BTreeSet::new();
            for instance in arrangement.groups().iter().flatten() {
                prop_assert!(found.insert(instance.clone()));
                prop_assert_eq!(arrangement.known_as(instance), instance);
            }
        }
    }
}
