//! Groups on screens that are not as they were.

use super::*;

const fn area(x: i32, y: i32, width: u32, height: u32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

fn monitor(name: &str, area: Area, dpi: u32) -> Monitor {
    Monitor {
        name: Some(name.to_owned()),
        area,
        work: Area {
            height: area.height - 40,
            ..area
        },
        dpi,
    }
}

fn saved(name: &str, width: i64, dpi: i64) -> SavedMonitor {
    SavedMonitor {
        name: Some(name.to_owned()),
        x: 0,
        y: 0,
        width,
        height: 1440,
        dpi,
    }
}

const fn bounds(x: i64, y: i64, width: i64, height: i64) -> Bounds {
    Bounds {
        x,
        y,
        width,
        height,
    }
}

/// Two beside each other, each 1000 by 600 with its title bar, and one as wide as both under them.
const THREE: [Bounds; 3] = [
    bounds(400, 100, 1000, 570),
    bounds(1400, 100, 1000, 570),
    bounds(400, 700, 2000, 570),
];

fn all<'a>(monitor: &'a SavedMonitor, fixed: bool) -> Vec<Saved<'a>> {
    let window = |bounds: &'a Bounds| Saved {
        monitor,
        bounds,
        fixed,
    };
    THREE.iter().map(window).collect()
}

fn areas(placed: &[(Corner, Size)]) -> Vec<Area> {
    placed
        .iter()
        .map(|(at, size)| Area::of(*at, *size))
        .collect()
}

#[test]
fn a_group_goes_back_to_where_it_was() {
    let was = saved("a", 2560, 96);
    let same = [monitor("a", area(0, 0, 2560, 1440), 96)];
    let placed = restore_together(&all(&was, false), &same).unwrap();
    let windows = [
        area(400, 100, 1000, 600),
        area(1400, 100, 1000, 600),
        area(400, 700, 2000, 600),
    ];
    assert_eq!(areas(&placed), windows);
    assert_eq!(restore_together(&all(&was, false), &[]), None);
    assert_eq!(restore_together(&[], &same), Some(Vec::new()));
}

#[test]
fn a_group_goes_to_another_screen_as_one() {
    let was = saved("a", 2560, 96);
    // As large, and at 150%.
    let larger = [monitor("b", area(0, 0, 3840, 2160), 144)];
    let placed = restore_together(&all(&was, false), &larger).unwrap();
    let windows = [
        area(600, 150, 1500, 900),
        area(2100, 150, 1500, 900),
        area(600, 1050, 3000, 900),
    ];
    assert_eq!(areas(&placed), windows);
    assert!(placed.iter().all(|(corner, _)| corner.dpi == 144));
    // Narrower: it moves to the left, and is made to fit.
    let narrow = [monitor("b", area(0, 0, 1600, 1440), 96)];
    let placed = restore_together(&all(&was, false), &narrow).unwrap();
    let windows = [
        area(0, 100, 800, 600),
        area(800, 100, 800, 600),
        area(0, 700, 1600, 600),
    ];
    assert_eq!(areas(&placed), windows);
    // Not with a window that keeps its size, nor where one would get too small.
    assert_eq!(restore_together(&all(&was, true), &narrow), None);
    let tiny = [monitor("b", area(0, 0, 300, 1440), 96)];
    assert_eq!(restore_together(&all(&was, false), &tiny), None);
}

fn piece(seen: Area) -> Piece {
    Piece {
        seen,
        least: (200, 150),
        fixed: false,
    }
}

#[test]
fn a_group_from_a_screen_that_is_gone_comes_back_as_one() {
    let were = [area(4000, 200, 900, 600), area(4900, 200, 900, 600)].map(piece);
    let left = [monitor("a", area(0, 0, 2560, 1440), 96)];
    // The system put the first one here, and the other over it.
    let first = area(1100, 300, 600, 400);
    let gathered = gather(&were, 144, first, &left).unwrap();
    assert_eq!(
        gathered,
        [area(1100, 300, 600, 400), area(1700, 300, 600, 400)]
    );
    let small = [monitor("a", area(0, 0, 1000, 1440), 96)];
    let gathered = gather(&were, 144, first, &small).unwrap();
    assert_eq!(gathered, [area(0, 300, 500, 400), area(500, 300, 500, 400)]);
    assert_eq!(gather(&were, 144, first, &[]), None);
}

#[test]
fn a_window_goes_beside_another_and_all_move_only_where_there_is_no_room() {
    let monitors = [
        monitor("a", area(0, 0, 1920, 1080), 96),
        monitor("b", area(1920, 0, 3840, 2160), 192),
    ];
    let group = [
        piece(area(900, 100, 500, 400)),
        piece(area(900, 500, 500, 300)),
    ];
    let window = piece(area(10, 10, 600, 500));
    let at = |side| snap_to(window, 96, &group, side, &monitors).unwrap();
    let [first, second] = group.map(|piece| piece.seen);
    let alone = area(300, 100, 600, 500);
    assert_eq!(at(Side::Left), [first, second, alone]);
    // Over the edge of the screen, so they all move left.
    let moved = [
        area(820, 100, 500, 400),
        area(820, 500, 500, 300),
        area(1320, 100, 600, 500),
    ];
    assert_eq!(at(Side::Right), moved);
    // From a screen of another scale, it is as large as it looked there.
    let far = piece(area(2000, 100, 1200, 1000));
    let from = snap_to(far, 192, &group, Side::Left, &monitors).unwrap();
    assert_eq!(from[2], alone);
    // Too wide together, they are all made smaller.
    let wide = piece(area(0, 0, 1920, 1040));
    let half = [area(0, 0, 960, 1040), area(960, 0, 960, 1040)];
    let both = snap_to(wide, 96, &[wide], Side::Right, &monitors);
    assert_eq!(both, Some(half.to_vec()));
    let fixed = Piece {
        fixed: true,
        ..wide
    };
    assert_eq!(snap_to(wide, 96, &[fixed], Side::Right, &monitors), None);
    assert_eq!(snap_to(wide, 96, &[], Side::Right, &monitors), None);
    assert_eq!(snap_to(wide, 96, &group, Side::Right, &[]), None);
}

#[test]
fn a_window_goes_past_those_that_are_there_already() {
    let monitors = [monitor("a", area(0, 0, 1920, 1080), 96)];
    let group = [
        piece(area(300, 100, 400, 300)),
        piece(area(700, 100, 400, 300)),
        piece(area(1100, 200, 300, 300)),
        piece(area(300, 400, 400, 300)),
    ];
    let window = piece(area(0, 600, 250, 200));
    let at = |side| {
        let placed = snap_to(window, 96, &group, side, &monitors).unwrap();
        *placed.last().unwrap()
    };
    assert_eq!(at(Side::Right), area(1400, 100, 250, 200));
    assert_eq!(at(Side::Bottom), area(300, 700, 250, 200));
    assert_eq!(at(Side::Left), area(50, 100, 250, 200), "nothing is there");
}

/// A window at 100% whose border, which the user does not see, is 7 pixels wide on each side.
fn window_at(x: i32, y: i32) -> WindowState {
    WindowState {
        corner: Corner {
            x: x - 7,
            y,
            dpi: 96,
        },
        size: Size::new(598, 370).unwrap(),
        seen: area(x, y, 600, 400),
        minimised: false,
        maximised: false,
        aside: false,
        focused: false,
    }
}

#[test]
fn a_group_goes_where_an_app_puts_one_of_it() {
    let monitors = [
        monitor("a", area(0, 0, 1920, 1080), 96),
        monitor("b", area(1920, 0, 3840, 2160), 192),
    ];
    let window = window_at(100, 100);
    let others = [area(700, 100, 400, 400)];
    let at = |x, y, scale| {
        let position = Position { x, y };
        move_together(&window, &others, scale, position, &monitors)
    };
    // Its corner is there, and so is the window that the user sees a border further in.
    let there = vec![area(-93, -50, 600, 400), area(507, -50, 400, 400)];
    assert_eq!(at(-100, -50, 96), (there, false));
    // On the other monitor they are twice as large.
    let there = vec![area(2007, 50, 1200, 800), area(3207, 50, 800, 800)];
    assert_eq!(at(2000, 50, 96), (there, true));
    // They have the scale of the other monitor already, where most of the group is.
    let there = vec![area(7, 0, 600, 400), area(607, 0, 400, 400)];
    assert_eq!(at(0, 0, 192), (there, false));
    // On no monitor they stay as large as they are, and not as on the first one.
    let far = Position { x: 9_000, y: 0 };
    let [a, b] = monitors;
    let parked = move_together(&window, &others, 96, far, &[b, a]);
    let there = vec![area(9_007, 0, 600, 400), area(9_607, 0, 400, 400)];
    assert_eq!(parked, (there, false));
    let gone = move_together(&window, &[], 96, Position { x: 5, y: 6 }, &[]);
    assert_eq!(gone, (vec![area(12, 6, 600, 400)], false));
}
