//! What a drag does to the windows that belong together, and to one alone.

use proptest::prelude::*;

use super::*;

/// From its left, top, right and bottom edges.
const fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
    Area {
        x: left,
        y: top,
        width: right.abs_diff(left),
        height: bottom.abs_diff(top),
    }
}

/// Holds the first of `windows`, with one other at 1000, 0 and a screen.
fn held(windows: &[Area]) -> Held {
    let piece = |seen: &Area| Piece {
        seen: *seen,
        least: (100, 100),
        fixed: false,
    };
    Held {
        windows: windows.iter().map(piece).collect(),
        dpi: 96,
        scale: 96,
        others: vec![area(1000, 0, 1400, 400)],
        work: vec![area(0, 0, 1920, 1040)],
        distance: 12,
    }
}

const PAIR: [Area; 2] = [area(100, 100, 300, 300), area(300, 100, 500, 300)];

#[test]
fn a_group_moves_as_one_and_meets_others() {
    let pair = held(&PAIR);
    let by = |x, y| pair.moved(area(100 + x, 100 + y, 300 + x, 300 + y), 96);
    assert_eq!(
        by(50, 60),
        [area(150, 160, 350, 360), area(350, 160, 550, 360)]
    );
    // Its second window is 10 short of the other one, and 5 below its top.
    assert_eq!(
        by(490, -95),
        [area(600, 0, 800, 200), area(800, 0, 1000, 200)]
    );
    // From a place that it left again, it goes where the pointer is.
    assert_eq!(by(450, 300)[0], area(550, 400, 750, 600));
}

#[test]
fn a_window_that_is_freed_goes_alone_and_meets_nothing() {
    let to = area(992, 5, 1192, 205);
    assert_eq!(held(&PAIR).alone(to), [to, PAIR[1]]);
}

#[test]
fn a_window_alone_has_the_size_that_the_system_gives_it() {
    let maximised = held(&[area(0, 0, 1920, 1040)]);
    let back = area(700, 500, 1000, 700);
    assert_eq!(maximised.moved(back, 96), [back]);
}

#[test]
fn a_group_keeps_its_lines_on_a_screen_of_another_scale() {
    let row = [
        area(0, 0, 333, 201),
        area(333, 0, 666, 201),
        area(333, 201, 666, 402),
    ];
    let mut held = held(&row);
    held.work.clear();
    let moved = held.moved(area(3000, 300, 3500, 602), 144);
    assert_eq!((moved[0].x, moved[0].y), (3000, 300));
    assert_eq!(moved[1].x, 3000 + 500, "333 pixels at 150%");
    assert_eq!(
        moved[2].y,
        moved[1].y + i32::try_from(moved[1].height).unwrap()
    );
    // Edges meet from as much further.
    let near = held.moved(area(500, 18, 1000, 320), 144);
    assert_eq!((near[0].x, near[0].y), (500, 0));
}

#[test]
fn a_group_across_two_screens_scales_once() {
    // As large as on the screen at 150%, though the user holds the window on the other one.
    let mut held = held(&PAIR);
    held.scale = 144;
    let to = area(5000, 100, 5200, 300);
    let there = [to, area(5200, 100, 5400, 300)];
    assert_eq!(held.moved(to, 96), there, "it is on the same screen still");
    assert_eq!(held.moved(to, 144), there);
    let twice = [area(5000, 100, 5267, 367), area(5267, 100, 5533, 367)];
    assert_eq!(held.moved(to, 192), twice, "that is at 200%");
}

#[test]
fn an_edge_takes_the_line_it_is_on_along_and_meets_the_rest_of_its_group() {
    // One above two, which share a line.
    let group = held(&[
        area(0, 200, 300, 400),
        area(300, 200, 600, 400),
        area(0, 0, 500, 200),
    ]);
    let to = |right| area(0, 200, right, 400);
    let sides = [Side::Right];
    let resized = group.resized(to(350), sides, 96);
    assert_eq!(
        resized,
        [to(350), area(350, 200, 600, 400), area(0, 0, 500, 200)]
    );
    // Within reach of where the one above ends, but the other is to stay 100 wide.
    let resized = group.resized(to(491), sides, 96);
    assert_eq!((resized[0], resized[1].x), (to(500), 500));
    let resized = group.resized(to(560), sides, 96);
    assert_eq!((resized[0], resized[1].x), (to(500), 500));
}

#[test]
fn a_corner_moves_two_edges() {
    let resized = held(&PAIR).resized(area(100, 100, 280, 250), [Side::Right, Side::Bottom], 96);
    assert_eq!(
        resized,
        [area(100, 100, 280, 250), area(280, 100, 500, 250)]
    );
}

fn windows() -> impl Strategy<Value = Vec<Area>> {
    let window = (-3000..3000, -3000..3000, 100_u32..1500, 100_u32..1500);
    let area = |(x, y, width, height)| Area {
        x,
        y,
        width,
        height,
    };
    prop::collection::vec(window.prop_map(area), 1..8)
}

proptest! {
    #[test]
    fn windows_that_move_keep_their_places_against_each_other(
        windows in windows(),
        (x, y) in (-3000..3000, -3000..3000),
    ) {
        let held = held(&windows);
        let to = Area { x, y, ..windows[0] };
        let moved = held.moved(to, 96);
        prop_assert!(moved[0].x.abs_diff(x) <= 12 && moved[0].y.abs_diff(y) <= 12);
        for (was, now) in windows.iter().zip(&moved) {
            let by = (now.x - was.x, now.y - was.y, now.width, now.height);
            prop_assert_eq!(by, (moved[0].x - windows[0].x, moved[0].y - windows[0].y, was.width, was.height));
        }
    }
}

#[test]
fn only_a_window_that_leaves_its_group_or_has_none_is_dropped_on_another() {
    let one = area(0, 0, 400, 300);
    let alone = held(&[one]);
    let of_two = held(&[one, area(400, 0, 800, 300)]);
    assert_eq!(
        [false, true].map(|freed| alone.may_drop(freed)),
        [true, true]
    );
    assert_eq!(
        [false, true].map(|freed| of_two.may_drop(freed)),
        [false, true]
    );
}
