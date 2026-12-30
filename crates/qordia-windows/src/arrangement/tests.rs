//! Who is in which group, as windows are let go, move away, and go.

use proptest::prelude::*;
use qordia_core::fakes::SequentialIdGen;

use super::*;

const SIZE: u32 = 200;

/// The id of window `n`.
pub(super) fn id(n: u64) -> InstanceId {
    InstanceId::generate(&SequentialIdGen::starting_at(n))
}

/// A window at `x`, `y`.
fn at(x: i32, y: i32) -> Area {
    Area {
        x,
        y,
        width: SIZE,
        height: SIZE,
    }
}

pub(super) fn places(windows: &[(u64, i32, i32)]) -> Places {
    let places = windows.iter().map(|(n, x, y)| (id(*n), at(*x, *y)));
    places.collect()
}

pub(super) fn groups(arrangement: &Arrangement) -> Vec<Vec<InstanceId>> {
    let groups = arrangement.groups().iter();
    let mut groups: Vec<Vec<InstanceId>> = groups.map(|g| g.iter().cloned().collect()).collect();
    groups.sort();
    groups
}

/// The groups that `ids` name.
pub(super) fn of(ids: &[&[u64]]) -> Vec<Vec<InstanceId>> {
    ids.iter()
        .map(|group| group.iter().map(|n| id(*n)).collect())
        .collect()
}

fn monitor(x: i32) -> Monitor {
    let area = Area {
        x,
        y: 0,
        width: 1000,
        height: 1000,
    };
    Monitor {
        area,
        ..crate::fakes::monitor()
    }
}

#[test]
fn a_window_joins_what_it_touches_as_the_user_lets_go() {
    let mut arrangement = Arrangement::default();
    let monitors = [monitor(0), monitor(1000)];
    let now = places(&[
        (1, 0, 0),
        (2, 200, 0),
        (3, 400, 0),
        (4, 0, 190),
        (5, 600, 500),
    ]);
    // Two others touch each other, but the user did not put them together.
    arrangement.join_touched(&id(1), &now, &monitors);
    assert_eq!(groups(&arrangement), of(&[&[1, 2]]));
    assert!(arrangement.others(&id(1)).eq([&id(2)]));
    assert_eq!(arrangement.others(&id(5)).count(), 0);
    arrangement.join_touched(&id(3), &now, &monitors);
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 3]]));
    // One that has gone meanwhile joins nothing.
    arrangement.join_touched(&id(9), &now, &monitors);
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 3]]));
}

#[test]
fn a_group_has_the_scale_of_one_window_for_as_long_as_that_is_in_it() {
    let mut arrangement = Arrangement::default();
    arrangement.scale_by(&id(1));
    arrangement.join([1, 2, 3].map(id));
    assert_eq!(arrangement.scaled_by(&id(2)), &id(2), "it was alone then");
    for scaled in [1, 3] {
        arrangement.scale_by(&id(scaled));
        for of in [1, 2, 3] {
            assert_eq!(arrangement.scaled_by(&id(of)), &id(scaled));
        }
    }
    arrangement.leave(&id(3));
    assert_eq!(arrangement.scaled_by(&id(1)), &id(1));
    assert_eq!(arrangement.scaled, BTreeSet::new());
}

#[test]
fn a_group_the_user_moves_joins_the_groups_it_touches() {
    let mut arrangement = Arrangement::default();
    let apart = [(1, 0, 0), (2, 200, 0), (3, 0, 500), (4, 200, 500)];
    arrangement.join([1, 2].map(id));
    arrangement.join([3, 4].map(id));
    arrangement.settle(&places(&apart));
    assert_eq!(groups(&arrangement), of(&[&[1, 2], &[3, 4]]));
    let together = [(1, 0, 0), (2, 200, 0), (3, 0, 200), (4, 200, 200)];
    let before = arrangement.clone();
    arrangement.settle(&places(&together));
    assert_eq!(arrangement.changed_from(&before), BTreeSet::new());
    arrangement.join_touched(&id(4), &places(&together), &[monitor(0)]);
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 3, 4]]));
    assert_eq!(arrangement.changed_from(&before).len(), 4);
}

#[test]
fn a_window_moves_to_the_group_of_another_unless_that_is_full() {
    let mut arrangement = Arrangement::default();
    arrangement.join([1, 2, 3].map(id));
    arrangement.join([4, 5].map(id));
    arrangement.move_to(&id(3), &id(5));
    assert_eq!(groups(&arrangement), of(&[&[1, 2], &[3, 4, 5]]));
    arrangement.move_to(&id(3), &id(4));
    assert_eq!(groups(&arrangement), of(&[&[1, 2], &[3, 4, 5]]));
    arrangement.move_to(&id(6), &id(7));
    assert_eq!(groups(&arrangement), of(&[&[1, 2], &[3, 4, 5], &[6, 7]]));

    let most = Limit::WindowsPerGroup.max();
    let mut arrangement = Arrangement::default();
    arrangement.join((1_u64..).take(most - 1).map(id));
    arrangement.move_to(&id(100), &id(1));
    arrangement.move_to(&id(101), &id(1));
    assert_eq!(arrangement.others(&id(1)).count(), most - 1);
    assert_eq!(arrangement.others(&id(101)).count(), 0);
}

#[test]
fn windows_on_two_monitors_do_not_join_though_their_edges_meet() {
    let mut arrangement = Arrangement::default();
    let now = places(&[(1, 800, 0), (2, 1000, 0)]);
    arrangement.join_touched(&id(1), &now, &[monitor(0), monitor(1000)]);
    assert_eq!(groups(&arrangement), of(&[]));
    arrangement.join_touched(&id(1), &now, &[monitor(500)]);
    assert_eq!(groups(&arrangement), of(&[&[1, 2]]));
}

#[test]
fn a_window_that_moves_away_leaves_and_may_part_the_others() {
    let mut arrangement = Arrangement::default();
    arrangement.join([1, 2, 3, 4].map(id));
    let row = [(1, 0, 0), (2, 200, 0), (3, 400, 0), (4, 600, 0)];
    arrangement.settle(&places(&row));
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 3, 4]]));
    let before = arrangement.clone();
    let parted = [(1, 0, 0), (2, 200, 700), (3, 400, 0), (4, 600, 0)];
    arrangement.settle(&places(&parted));
    assert_eq!(groups(&arrangement), of(&[&[3, 4]]));
    let changed = arrangement.changed_from(&before);
    assert_eq!(changed, [1, 2, 3, 4].map(id).into());
}

#[test]
fn a_group_stays_while_one_of_its_windows_is_minimised_or_maximised() {
    let mut arrangement = Arrangement::default();
    arrangement.join([1, 2, 3].map(id));
    // The second is, which was between the others.
    let apart = places(&[(1, 0, 0), (3, 400, 0), (4, 600, 0)]);
    arrangement.settle(&apart);
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 3]]));
    arrangement.join_touched(&id(3), &apart, &[]);
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 3, 4]]));
    // Nor does one that is join what is where it was.
    arrangement.join_touched(&id(5), &apart, &[]);
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 3, 4]]));
    let back = places(&[(1, 0, 0), (2, 0, 500), (3, 400, 0), (4, 600, 0)]);
    arrangement.settle(&back);
    assert_eq!(groups(&arrangement), of(&[&[3, 4]]));
}

#[test]
fn a_window_that_leaves_may_part_the_others() {
    let mut arrangement = Arrangement::default();
    arrangement.join([1, 2, 3, 4, 5].map(id));
    let row = [
        (1, 0, 0),
        (2, 200, 0),
        (3, 400, 0),
        (4, 600, 0),
        (5, 800, 0),
    ];
    arrangement.leave(&id(3));
    assert_eq!(groups(&arrangement), of(&[&[1, 2, 4, 5]]));
    arrangement.settle(&places(&row));
    assert_eq!(groups(&arrangement), of(&[&[1, 2], &[4, 5]]));
}

#[test]
fn a_group_holds_only_so_many_windows() {
    let most = u64::try_from(Limit::WindowsPerGroup.max()).unwrap();
    let row = |n: u64| (id(n), at(i32::try_from(n).unwrap() * 200, 0));
    let now: Places = (0..=most).map(row).collect();
    let mut arrangement = Arrangement::default();
    arrangement.join((1..most).map(id));
    arrangement.join_touched(&id(most), &now, &[]);
    assert_eq!(
        arrangement.others(&id(1)).count() + 1,
        Limit::WindowsPerGroup.max()
    );
    arrangement.join_touched(&id(0), &now, &[]);
    assert_eq!(arrangement.others(&id(0)).count(), 0);
    assert_eq!(
        arrangement.others(&id(1)).count() + 1,
        Limit::WindowsPerGroup.max()
    );
    // A layout that names too many, or one twice, or one alone.
    let mut arrangement = Arrangement::default();
    arrangement.join((0..=most).map(id));
    assert_eq!(
        arrangement.others(&id(1)).count() + 1,
        Limit::WindowsPerGroup.max()
    );
    arrangement.join([1, most, most].map(id));
    assert_eq!(arrangement.groups().len(), 1);
}

#[derive(Clone, Debug)]
enum Op {
    Drop(u64, i32, i32),
    Move(u64, i32, i32),
    Leave(u64),
    Close(u64),
    Join(Vec<u64>),
}

fn op() -> impl Strategy<Value = Op> {
    // On a grid, so that windows often touch.
    let window = || (0_u64..40, 0_i32..7, 0_i32..7);
    prop_oneof![
        window().prop_map(|(n, x, y)| Op::Drop(n, x * 200, y * 200)),
        window().prop_map(|(n, x, y)| Op::Move(n, x * 100, y * 100)),
        (0_u64..40).prop_map(Op::Leave),
        (0_u64..40).prop_map(Op::Close),
        prop::collection::vec(0_u64..40, 0..40).prop_map(Op::Join),
    ]
}

/// Miri interprets every step, so it gets shorter sequences.
pub(super) const MAX_OPS: usize = if cfg!(miri) { 20 } else { 120 };

proptest! {
    #[test]
    fn no_window_is_in_two_groups_and_no_group_is_too_small_or_large(
        ops in prop::collection::vec(op(), 0..MAX_OPS),
    ) {
        let mut arrangement = Arrangement::default();
        let mut now = Places::new();
        for op in ops {
            match op {
                Op::Drop(n, x, y) => {
                    now.insert(id(n), at(x, y));
                    arrangement.join_touched(&id(n), &now, &[]);
                }
                Op::Move(n, x, y) => {
                    now.insert(id(n), at(x, y));
                }
                Op::Leave(n) => arrangement.leave(&id(n)),
                Op::Close(n) => {
                    now.remove(&id(n));
                    arrangement.leave(&id(n));
                }
                Op::Join(windows) => arrangement.join(windows.into_iter().map(id)),
            }
            let mut found = BTreeSet::new();
            for group in arrangement.groups() {
                prop_assert!((2..=Limit::WindowsPerGroup.max()).contains(&group.len()));
                prop_assert!(group.iter().all(|instance| found.insert(instance.clone())));
            }
        }
        arrangement.settle(&now);
        let shown = |group: &&BTreeSet<InstanceId>| group.iter().all(|one| now.contains_key(one));
        for group in arrangement.groups().iter().filter(shown) {
            let touches = |a: &InstanceId, b: &InstanceId| a != b && touch(now[a], now[b], 1, SLACK);
            prop_assert!(group.iter().all(|a| group.iter().any(|b| touches(a, b))));
        }
    }
}
