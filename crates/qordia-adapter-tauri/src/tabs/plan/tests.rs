use super::*;
use qordia_core::fakes::SequentialIdGen;
use qordia_windows::TabText;

pub(in crate::tabs) fn ids<const N: usize>() -> [InstanceId; N] {
    let ids = SequentialIdGen::new();
    core::array::from_fn(|_| InstanceId::generate(&ids))
}

pub(in crate::tabs) fn sharing(frames: &[&[&InstanceId]]) -> Arrangement {
    let mut arrangement = Arrangement::default();
    for frame in frames {
        let windows: Vec<InstanceId> = frame.iter().copied().cloned().collect();
        arrangement.share(&windows, None);
    }
    arrangement
}

/// With as many frames, whose strips have loaded.
fn with_frames(count: usize) -> Known {
    let mut known = Known::default();
    for _ in 0..count {
        let label = known.add_frame();
        load(&mut known, &label);
    }
    known
}

fn load(known: &mut Known, label: &str) {
    let frame = known.frames.get_mut(label).unwrap();
    frame.strip = Some(Channel::new(|_| Ok(())));
}

/// Has the pages be where the frames of `plan` want them.
fn lend(known: &mut Known, plan: &Plan) {
    known.lent.clear();
    for (label, tabs) in &plan.frames {
        let pages = tabs.windows().iter().cloned();
        known.lent.extend(pages.map(|page| (page, label.clone())));
    }
}

fn windows(plan: &Plan) -> Vec<(&str, &[InstanceId])> {
    let frames = plan.frames.iter();
    frames
        .map(|(label, tabs)| (label.as_str(), tabs.windows()))
        .collect()
}

#[test]
fn a_frame_is_made_once_for_the_tabs_that_have_none() {
    let [a, b] = ids();
    let arrangement = sharing(&[&[&a, &b]]);
    let mut known = Known::default();
    assert_eq!(known.plan(&arrangement).missing, arrangement.frames());
    let label = known.add_frame();
    let plan = known.plan(&arrangement);
    assert_eq!(
        (plan.missing, plan.frames),
        (vec![], vec![]),
        "it still loads"
    );
    load(&mut known, &label);
    let plan = known.plan(&arrangement);
    assert_eq!(windows(&plan), [("strip:1", &[a, b][..])]);
    assert_eq!((plan.idle.len(), plan.leaving.len()), (0, 0));
}

#[test]
fn a_frame_keeps_its_tabs_though_the_one_it_is_known_by_leaves_or_is_made_again() {
    let [a, b, c, d] = ids();
    let mut known = with_frames(2);
    let plan = known.plan(&sharing(&[&[&a, &b, &c]]));
    let [(label, _)] = &plan.frames[..] else {
        panic!("{plan:?}");
    };
    lend(&mut known, &plan);
    // Its page is not there while its window is made again.
    known.lent.remove(&a);
    known.waiting.insert(a.clone());
    assert!(known.waits(&a) && !known.waits(&b) && !known.waits(&d));
    let plan = known.plan(&sharing(&[&[&a, &b, &c]]));
    assert_eq!(plan.frames[0].0, *label);
    lend(&mut known, &plan);
    let plan = known.plan(&sharing(&[&[&d, &a], &[&b, &c]]));
    let two = plan.frames.iter().find(|(_, tabs)| *tabs.known_as() == b);
    assert_eq!(two.unwrap().0, *label);
    assert_eq!(plan.frames.len(), 2);
    assert_eq!((plan.idle.len(), plan.missing), (0, vec![]));
}

#[test]
fn a_frame_for_other_tabs_goes_to_their_place() {
    let [a, b, c] = ids();
    let mut known = with_frames(1);
    let plan = known.plan(&sharing(&[&[&a, &b]]));
    lend(&mut known, &plan);
    known.frames.get_mut("strip:1").unwrap().is_placed = true;
    let plan = known.plan(&sharing(&[&[&a, &b, &c]]));
    assert_eq!(windows(&plan)[0].0, "strip:1");
    assert!(known.frames["strip:1"].is_placed, "it has its tabs still");
    let plan = known.plan(&sharing(&[&[&c, &b]]));
    assert_eq!(windows(&plan)[0].0, "strip:1");
    assert!(!known.frames["strip:1"].is_placed);
}

#[test]
fn only_the_tabs_that_no_frame_is_made_for_go_without() {
    let [a, b, c, d] = ids();
    let arrangement = sharing(&[&[&a, &b], &[&c, &d]]);
    let mut known = Known::default();
    let _loading = known.add_frame();
    assert_eq!(known.plan(&arrangement).missing.len(), 1);
}

#[test]
fn a_frame_is_in_screenshots_again_once_its_last_protected_page_has_left() {
    let [a, b, c] = ids();
    let mut known = with_frames(1);
    known.protected.extend([a.clone(), b.clone()]);
    let plan = known.plan(&sharing(&[&[&a, &b, &c]]));
    lend(&mut known, &plan);
    assert!(!known.unprotects("strip:1"));
    known.frames.get_mut("strip:1").unwrap().is_protected = true;
    known.returns(&a);
    assert!(!known.unprotects("strip:1"));
    known.returns(&b);
    assert!(known.unprotects("strip:1"));
    assert!(!known.unprotects("strip:1"), "it is already");
}

#[test]
fn a_window_goes_where_it_was_dragged_out_to() {
    let [a, b, c] = ids();
    let mut known = with_frames(1);
    let plan = known.plan(&sharing(&[&[&a, &b, &c]]));
    lend(&mut known, &plan);
    known.out = Some((b.clone(), Out::Held));
    let plan = known.plan(&sharing(&[]));
    assert_eq!(plan.leaving, [(a, None), (b, Some(Out::Held)), (c, None)]);
    assert_eq!(known.out, None);
}

#[test]
fn windows_leave_when_their_frame_is_over_and_others_may_have_it() {
    let [a, b, c] = ids();
    let mut known = with_frames(1);
    let plan = known.plan(&sharing(&[&[&a, &b]]));
    lend(&mut known, &plan);
    let plan = known.plan(&sharing(&[&[&c, &b]]));
    assert_eq!(plan.leaving, [(a, None)]);
    assert_eq!(windows(&plan), [("strip:1", &[c.clone(), b.clone()][..])]);
    lend(&mut known, &plan);
    let plan = known.plan(&sharing(&[]));
    assert_eq!(plan.leaving, [(b, None), (c, None)]);
    assert_eq!(plan.idle, ["strip:1"]);
}

/// How tabs behave, with no words.
fn tabbing() -> Tabbing {
    Tabbing {
        close_buttons: true,
        text: TabText::default(),
    }
}

#[test]
fn a_frame_waits_for_the_next_tabs_once_the_pages_of_apps_have_loaded() {
    let [a, b, c, d] = ids();
    let none = sharing(&[]);
    let mut known = Known {
        how: Some(tabbing()),
        ..Known::default()
    };
    known.open.insert(a.clone());
    assert!(!known.plan(&none).is_short, "one window has no other");
    known.open.insert(b.clone());
    known.loading.insert(b.clone());
    assert!(!known.plan(&none).is_short, "one still loads");
    known.loading.clear();
    assert!(known.plan(&none).is_short);
    let label = known.add_frame();
    assert_eq!(known.plan(&none), Plan::default(), "it is on its way");
    load(&mut known, &label);
    assert_eq!(known.plan(&none).spare, Some(label.clone()));

    // Two windows get it, and another is to wait. The one that is done with waits in its place.
    let two = sharing(&[&[&a, &b]]);
    let plan = known.plan(&two);
    assert_eq!((plan.frames.len(), plan.is_short), (1, true));
    lend(&mut known, &plan);
    let next = known.add_frame();
    let four = known.plan(&sharing(&[&[&a, &b], &[&c, &d]]));
    assert_eq!(
        (four.missing.len(), four.is_short),
        (0, false),
        "they take that one"
    );
    load(&mut known, &next);
    assert_eq!(known.plan(&two).spare, Some(next.clone()));
    let plan = known.plan(&none);
    assert_eq!(
        (plan.idle, plan.spare),
        (vec![label.clone()], Some(next.clone()))
    );

    known.frames.get_mut(&next).unwrap().lost = Some(Lost::Failing);
    let plan = known.plan(&none);
    assert_eq!(
        (plan.idle, plan.spare),
        (vec![next.clone()], Some(label.clone()))
    );
    known.frames.remove(&next);
    known.frames.get_mut(&label).unwrap().lost = Some(Lost::Failing);
    let plan = known.plan(&none);
    assert_eq!((plan.idle, plan.is_short), (vec![label.clone()], true));
    known.how = None;
    assert!(!known.plan(&none).is_short, "there are no tabs");
}

#[test]
fn no_frame_is_made_to_wait_while_the_pages_that_ended_with_the_browser_are_not_back() {
    let [a, b] = ids();
    let mut known = with_frames(1);
    known.how = Some(tabbing());
    known.open.extend([a, b]);
    // One whose strip had not loaded yet never will.
    let label = known.add_frame();
    for frame in known.frames.values_mut() {
        frame.lost = Some(Lost::Ended);
    }
    let plan = known.plan(&sharing(&[]));
    assert_eq!((plan.idle.len(), plan.is_short), (2, false));
    known.frames.retain(|other, _| *other == label);
    assert_eq!(known.plan(&sharing(&[])).idle, [label]);
    known.frames.clear();
    assert!(known.plan(&sharing(&[])).is_short);
}

#[test]
fn an_empty_frame_is_taken_before_one_that_pages_still_leave() {
    let [a, b, c, d] = ids();
    let mut known = with_frames(1);
    let plan = known.plan(&sharing(&[&[&a, &b]]));
    lend(&mut known, &plan);
    let label = known.add_frame();
    load(&mut known, &label);
    let plan = known.plan(&sharing(&[&[&c, &d]]));
    assert_eq!(windows(&plan), [("strip:2", &[c, d][..])]);
    assert_eq!(plan.idle, ["strip:1"]);
}

#[test]
fn a_window_that_closes_is_no_tab_even_before_the_runtime_hears_of_it() {
    let [a, b, c] = ids();
    let mut known = with_frames(1);
    let arrangement = sharing(&[&[&a, &b, &c]]);
    let plan = known.plan(&arrangement);
    lend(&mut known, &plan);
    known.closes(&a);
    let plan = known.plan(&arrangement);
    assert_eq!(windows(&plan), [("strip:1", &[b.clone(), c.clone()][..])]);
    assert_eq!(plan.leaving, [(a, None)]);
    known.closes(&b);
    let plan = known.plan(&arrangement);
    assert_eq!(
        (plan.frames.len(), plan.leaving),
        (0, vec![(b, None), (c, None)])
    );
    known.plan(&sharing(&[]));
    assert!(known.closing.is_empty(), "the runtime knows now");
}

#[test]
fn a_frame_borrows_the_pages_that_are_there_and_that_it_does_not_have() {
    let [a, b, c] = ids();
    let mut known = with_frames(1);
    known.open.extend([a.clone(), b.clone()]);
    let plan = known.plan(&sharing(&[&[&a, &b, &c]]));
    let (label, tabs) = &plan.frames[0];
    assert_eq!(known.newcomers(label, tabs), [a.clone(), b.clone()]);
    known.lends(&a, label);
    assert_eq!(known.newcomers(label, tabs), core::slice::from_ref(&b));
    assert_eq!(known.returns(&a).as_ref(), Some(label));
    assert_eq!(known.newcomers(label, tabs), [a, b]);
}

#[test]
fn the_keyboard_stays_with_its_window_or_goes_to_what_shows_in_its_place() {
    let [a, b, c] = ids();
    let mut known = with_frames(1);
    known.open.extend([a.clone(), b.clone(), c.clone()]);
    let arrangement = sharing(&[&[&a, &b, &c]]);
    let plan = known.plan(&arrangement);
    lend(&mut known, &plan);
    assert_eq!(
        known.heir(Some(b.clone()), |_| false, &plan),
        Some(b.clone())
    );
    let held = Plan {
        leaving: vec![(b.clone(), None), (c.clone(), Some(Out::Held))],
        ..Plan::default()
    };
    assert_eq!(
        known.heir(Some(b.clone()), |_| false, &held),
        Some(c.clone())
    );
    // An app hides one, whose window is still open.
    let hides_a = |instance: &InstanceId| *instance == a;
    let without_a = known.plan(&sharing(&[&[&b, &c]]));
    assert_eq!(
        known.heir(Some(a.clone()), hides_a, &without_a),
        Some(b.clone())
    );
    let apart = known.plan(&sharing(&[]));
    assert_eq!(
        known.heir(Some(a.clone()), hides_a, &apart),
        Some(b.clone())
    );
    known.closes(&a);
    let plan = known.plan(&arrangement);
    assert_eq!(
        known.heir(Some(a.clone()), |_| false, &plan),
        Some(b.clone())
    );
    known.closes(&b);
    let plan = known.plan(&arrangement);
    assert_eq!(known.heir(Some(b), |_| false, &plan), Some(c));
}

#[test]
fn what_the_user_drops_on_a_strip_goes_between_the_tabs_there() {
    let mut frame = Frame::default();
    assert_eq!(frame.place_at(50), None);
    let places = |frame: &Frame, at: [i32; 5]| at.map(|across| frame.place_at(across).unwrap());
    frame.middles = vec![-40, 60, 160];
    assert_eq!(places(&frame, [-90, 0, 60, 61, 900]), [0, 1, 1, 2, 3]);
    frame.middles.reverse();
    assert_eq!(places(&frame, [900, 100, 60, 59, -90]), [0, 1, 1, 2, 3]);
}
