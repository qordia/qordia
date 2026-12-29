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

#[test]
fn a_group_from_a_screen_that_is_gone_comes_back_as_one() {
    let piece = |seen| Piece {
        seen,
        least: (200, 150),
        fixed: false,
    };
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
