//! Where windows meet, and how the lines they share move, scale and fit.

use proptest::prelude::*;

use super::*;
use crate::geometry::{logical, physical};

const SCREEN: Area = area(0, 0, 1920, 1040);

const SIDES: [Side; 4] = [Side::Left, Side::Top, Side::Right, Side::Bottom];

/// From its left, top, right and bottom edges.
const fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
    Area {
        x: left,
        y: top,
        width: right.abs_diff(left),
        height: bottom.abs_diff(top),
    }
}

const fn piece(seen: Area) -> Piece {
    Piece {
        seen,
        least: (200, 150),
        fixed: false,
    }
}

const fn corner(x: i32, y: i32, dpi: u32) -> Corner {
    Corner { x, y, dpi }
}

fn seen(windows: &[Piece]) -> Vec<Area> {
    windows.iter().map(|window| window.seen).collect()
}

#[test]
fn a_window_meets_an_edge_within_reach_and_no_other() {
    let other = [area(500, 100, 900, 500)];
    let at = |window| snap(&[window], &other, &[SCREEN], 12);
    assert_eq!(at(area(92, 105, 492, 505)), (8, -5), "beside it, in line");
    assert_eq!(at(area(80, 300, 480, 700)), (0, 0), "out of reach");
    assert_eq!(at(area(488, 512, 888, 700)), (12, -12), "under it");
    assert_eq!(at(area(92, 600, 492, 900)), (0, 0), "too far below it");
    assert_eq!(
        at(area(1500, 3, 1911, 403)),
        (9, -3),
        "the corner of the screen"
    );
    assert_eq!(snap(&[area(5, 5, 300, 300)], &[], &[], 12), (0, 0));
}

#[test]
fn a_group_meets_by_whichever_window_is_nearest() {
    let group = [area(100, 100, 300, 300), area(300, 100, 495, 300)];
    let other = [area(500, 100, 900, 300)];
    assert_eq!(snap(&group, &other, &[], 12), (5, 0));
}

#[test]
fn an_edge_the_user_drags_meets_others_and_the_screen() {
    let other = [area(500, 100, 900, 500)];
    let window = area(100, 200, 492, 495);
    let at = |window, side| snap_edge(window, side, &other, &[SCREEN], 12);
    assert_eq!(at(window, Side::Right), 8);
    assert_eq!(at(window, Side::Bottom), 5);
    assert_eq!(at(window, Side::Left), 0);
    assert_eq!(at(area(600, 510, 900, 1035), Side::Top), -10);
    assert_eq!(at(area(600, 510, 900, 1035), Side::Bottom), 5);
    // The screen's left edge is not where a window ends.
    assert_eq!(at(area(-300, 600, -5, 800), Side::Right), 0);
}

#[test]
fn windows_touch_along_an_edge_and_not_at_a_corner() {
    let window = area(0, 0, 100, 100);
    assert!(touch(window, area(100, 50, 200, 150), 24, 0));
    assert!(touch(area(20, 100, 80, 200), window, 24, 0));
    assert!(!touch(window, area(100, 90, 200, 190), 24, 0));
    assert!(!touch(window, area(100, 100, 200, 200), 1, 0));
    assert!(!touch(window, area(101, 0, 201, 100), 1, 0));
    assert!(touch(window, area(101, 0, 201, 100), 1, 1));
    assert!(touch(window, area(99, 0, 199, 100), 1, 1));
}

/// One window on the left, and two on the right of it.
fn three() -> [Piece; 3] {
    [
        piece(area(0, 0, 500, 1000)),
        piece(area(500, 0, 900, 400)),
        piece(area(500, 400, 900, 1000)),
    ]
}

/// Moves the edge `side` of the window `of`, and answers where it is then.
fn line(windows: &mut [Piece], of: usize, side: Side, to: i32) -> i32 {
    windows.swap(0, of);
    move_line(windows, side, to);
    let at = side.of(windows[0].seen);
    windows.swap(0, of);
    at
}

#[test]
fn a_shared_line_moves_every_window_on_it() {
    let mut windows = three();
    assert_eq!(line(&mut windows, 0, Side::Right, 600), 600);
    let expected = [
        area(0, 0, 600, 1000),
        area(600, 0, 900, 400),
        area(600, 400, 900, 1000),
    ];
    assert_eq!(seen(&windows), expected);
    assert_eq!(line(&mut windows, 0, Side::Right, 850), 700);
    assert_eq!(line(&mut windows, 1, Side::Left, 0), 200);
    assert_eq!(line(&mut windows, 2, Side::Top, 0), 150);
    move_line(&mut [], Side::Top, 7);
}

#[test]
fn a_line_stays_where_a_window_on_it_cannot_change() {
    let mut windows = three();
    windows[2].fixed = true;
    assert_eq!(line(&mut windows, 0, Side::Right, 600), 500);
    assert_eq!(seen(&windows), seen(&three()).as_slice());
    assert_eq!(line(&mut windows, 0, Side::Left, 50), 50);
    // Neither can give way.
    let mut windows = three();
    windows[0].least.0 = 600;
    windows[1].least.0 = 500;
    assert_eq!(line(&mut windows, 0, Side::Right, 550), 500);
}

#[test]
fn a_window_under_its_least_size_does_not_jump_to_it() {
    let mut windows = three();
    windows[0].least.0 = 510;
    assert_eq!(line(&mut windows, 0, Side::Right, 500), 500);
    assert_eq!(line(&mut windows, 0, Side::Right, 490), 500);
    assert_eq!(line(&mut windows, 0, Side::Right, 520), 520);
}

#[test]
fn a_group_scales_around_the_window_that_moves() {
    let windows = [area(333, 0, 777, 501), area(0, 0, 333, 501)];
    let scaled = at_scale(&windows, corner(2000, 10, 144), 96);
    assert_eq!(
        scaled,
        [area(2000, 10, 2666, 762), area(1501, 10, 2000, 762)]
    );
    assert_eq!(at_scale(&[], corner(0, 0, 144), 96), []);
}

#[test]
fn edges_that_nearly_meet_go_on_one_line() {
    let mut windows = [
        piece(area(0, 0, 499, 1000)),
        piece(area(501, 1, 900, 400)),
        piece(area(500, 401, 901, 999)),
    ];
    windows[2].fixed = true;
    close_up(&mut windows);
    let expected = [
        area(0, 0, 500, 999),
        area(500, 0, 901, 401),
        area(500, 401, 901, 999),
    ];
    assert_eq!(seen(&windows), expected);
}

#[test]
fn windows_that_cannot_change_size_close_up_in_any_order() {
    let fixed = |seen| Piece {
        fixed: true,
        ..piece(seen)
    };
    let pair = [fixed(area(501, 0, 901, 400)), fixed(area(0, 0, 499, 400))];
    for order in [[0, 1], [1, 0]] {
        let mut windows = order.map(|at| pair[at]);
        close_up(&mut windows);
        assert!(
            touch(windows[0].seen, windows[1].seen, 400, 0),
            "{windows:?}"
        );
    }
}

#[test]
fn an_edge_goes_to_the_nearest_of_two_lines() {
    let mut windows = [
        piece(area(500, 0, 900, 400)),
        piece(area(504, 400, 900, 800)),
        piece(area(0, 400, 503, 800)),
    ];
    close_up(&mut windows);
    assert_eq!(windows[2].seen, area(0, 400, 504, 800));
}

#[test]
fn a_group_fits_into_a_work_area_as_one() {
    let small = area(0, 0, 600, 500);
    let moved = [
        piece(area(2000, 0, 2300, 400)),
        piece(area(2300, 0, 2600, 400)),
    ];
    let there = [area(0, 0, 300, 400), area(300, 0, 600, 400)];
    assert_eq!(fit(&moved, small).as_deref(), Some(&there[..]));
    let shrunk = [
        area(0, 0, 333, 500),
        area(333, 0, 600, 200),
        area(333, 200, 600, 500),
    ];
    assert_eq!(fit(&three(), small).as_deref(), Some(&shrunk[..]));
    assert_eq!(
        fit(&three(), area(0, 0, 400, 500)),
        None,
        "one would be too narrow"
    );
    let mut windows = three();
    windows[1].fixed = true;
    assert_eq!(fit(&windows, small), None);
    assert_eq!(fit(&[], small), None);
}

#[test]
fn a_window_goes_beside_another() {
    let (window, to) = (area(5, 5, 305, 205), area(1000, 400, 1500, 800));
    let at = |side| beside(window, to, side, &[]);
    assert_eq!(at(Side::Left), area(700, 400, 1000, 600));
    assert_eq!(at(Side::Right), area(1500, 400, 1800, 600));
    assert_eq!(at(Side::Top), area(1000, 200, 1300, 400));
    assert_eq!(at(Side::Bottom), area(1000, 800, 1300, 1000));
}

prop_compose! {
    fn any_area()(
        x in -5000_i32..5000, y in -5000_i32..5000,
        width in 200_u32..3000, height in 150_u32..3000,
    ) -> Area {
        Area { x, y, width, height }
    }
}

prop_compose! {
    /// Windows that share the lines of a grid, as those of a group do.
    fn any_group()(
        columns in prop::collection::vec(200_u32..900, 1..4),
        rows in prop::collection::vec(150_u32..700, 1..4),
        (x, y) in (-3000_i32..3000, -3000_i32..3000),
    ) -> Vec<Piece> {
        let mut windows = Vec::new();
        let mut top = y;
        for height in &rows {
            let mut left = x;
            for width in &columns {
                windows.push(piece(Area { x: left, y: top, width: *width, height: *height }));
                left = left.saturating_add_unsigned(*width);
            }
            top = top.saturating_add_unsigned(*height);
        }
        windows
    }
}

/// Every pair of `before` that touched still does in `after`, and no two changed place.
fn keeps_shape(before: &[Area], after: &[Area]) -> bool {
    let pairs = || (0..before.len()).flat_map(|a| (0..before.len()).map(move |b| (a, b)));
    pairs().all(|(a, b)| {
        let touches = touch(before[a], before[b], 1, 0);
        let orders = AXES.into_iter().all(|axis| {
            let span = |of: &[Area], at: usize| axis.span(of[at]);
            let ended = span(before, a).1 <= span(before, b).0;
            !ended || span(after, a).1 <= span(after, b).0
        });
        (!touches || touch(after[a], after[b], 1, 0)) && orders
    })
}

/// `windows` as they come back from a layout, which has where each starts and how large it is, in logical
/// pixels. They come back in the order that `order` picks.
fn restored(windows: &[Piece], dpi: u32, order: &[prop::sample::Index]) -> Vec<Piece> {
    let near = |at: i32| physical(logical(at.into(), dpi), dpi);
    let mut all = windows.to_vec();
    for Piece { seen, .. } in &mut all {
        let [width, height] = [seen.width, seen.height].map(|it| near(it.cast_signed()));
        *seen = Area {
            x: near(seen.x),
            y: near(seen.y),
            width: width.unsigned_abs(),
            height: height.unsigned_abs(),
        };
    }
    let mut places: Vec<usize> = (0..all.len()).collect();
    for (at, with) in order.iter().enumerate().take(all.len()) {
        let with = with.index(all.len());
        all.swap(at, with);
        places.swap(at, with);
    }
    close_up(&mut all);
    let mut all: Vec<(usize, Piece)> = places.into_iter().zip(all).collect();
    all.sort_by_key(|(place, _)| *place);
    all.into_iter().map(|(_, piece)| piece).collect()
}

proptest! {
    #[test]
    fn nothing_snaps_further_than_the_reach(
        moving in prop::collection::vec(any_area(), 1..4),
        others in prop::collection::vec(any_area(), 0..6),
        reach in 0_u32..100,
    ) {
        let (x, y) = snap(&moving, &others, &[SCREEN], reach);
        prop_assert!(x.unsigned_abs() <= reach && y.unsigned_abs() <= reach);
        for side in SIDES {
            let by = snap_edge(moving[0], side, &others, &[SCREEN], reach);
            prop_assert!(by.unsigned_abs() <= reach);
        }
    }

    #[test]
    fn a_line_goes_no_further_than_the_least_sizes_and_the_group_holds(
        group in any_group(), of in any::<prop::sample::Index>(), to in -9000_i32..9000,
    ) {
        for side in SIDES {
            let (mut windows, of) = (group.clone(), of.index(group.len()));
            let at = line(&mut windows, of, side, to);
            prop_assert_eq!(side.of(windows[of].seen), at);
            prop_assert!(windows.iter().all(|w| w.seen.width >= 200 && w.seen.height >= 150));
            prop_assert!(keeps_shape(&seen(&group), &seen(&windows)));
        }
    }

    #[test]
    fn a_group_holds_at_every_scale_and_in_every_work_area(
        group in any_group(), of in any::<prop::sample::Index>(),
        (from, to) in (96_u32..=288, 96_u32..=288), work in any_area(),
    ) {
        let mut windows = seen(&group);
        windows.swap(0, of.index(group.len()));
        let there = at_scale(&windows, corner(50, 60, to), from);
        prop_assert_eq!((there[0].x, there[0].y), (50, 60));
        prop_assert!(keeps_shape(&windows, &there));
        if let Some(fitted) = fit(&group, work) {
            prop_assert!(keeps_shape(&seen(&group), &fitted));
            for axis in AXES {
                let (start, end) = axis.span(work);
                let within = |area: &Area| axis.span(*area).0 >= start && axis.span(*area).1 <= end;
                prop_assert!(fitted.iter().all(within));
            }
        }
    }

    #[test]
    fn a_group_is_whole_and_stays_there_however_often_it_is_restored(
        group in any_group(), dpi in 96_u32..=288, order in any::<[prop::sample::Index; 4]>(),
        fixed in any::<prop::sample::Index>(),
    ) {
        let mut group = group;
        let fixed = fixed.index(group.len());
        group[fixed].fixed = true;
        let once = restored(&group, dpi, &[]);
        prop_assert!(keeps_shape(&seen(&group), &seen(&once)));
        for (was, now) in group.iter().zip(&once) {
            for side in SIDES {
                prop_assert!((side.of(was.seen) - side.of(now.seen)).abs() <= 3);
            }
        }
        prop_assert_eq!(seen(&restored(&once, dpi, &order)), seen(&once));
    }

    #[test]
    fn a_window_sent_to_another_touches_the_group_and_covers_none_of_it(
        group in any_group(), to in any::<prop::sample::Index>(),
        side in prop::sample::select(SIDES.to_vec()),
        (width, height) in (100_u32..1500, 100_u32..1500),
    ) {
        let window = Area { x: 0, y: 0, width, height };
        let place = beside(window, group[to.index(group.len())].seen, side, &group);
        let group = seen(&group);
        prop_assert!(group.iter().any(|area| touch(place, *area, 1, 0)));
        let covers = |area: &Area| {
            let (width, height) = area.shared(place);
            width > 0 && height > 0
        };
        prop_assert!(!group.iter().any(covers));
    }
}
