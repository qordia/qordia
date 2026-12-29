//! Where windows come back to, and how.

use core::time::Duration;

use qordia_core::InstanceId;
use qordia_windows::fakes::{Request, maximised, monitor};
use qordia_windows::{Area, Corner, HostEvent, Monitor, PageFailure, Size, Spot};

use crate::layouts::{SAVED, move_to, open, opened};
use crate::support::{Desk, desk};

/// Where a window goes that a test moves to 300, 200.
const OWN: Option<Spot> = Some(Spot::Corner(Corner {
    x: 300,
    y: 200,
    dpi: 96,
}));

/// The user maximises the window of `instance`.
fn maximise(desk: &Desk, instance: &InstanceId) {
    let (corner, size) = maximised();
    let resized = HostEvent::Resized {
        instance: instance.clone(),
        size,
        maximised: true,
        seen: monitor().work,
    };
    desk.runtime.on_host_event(&resized).unwrap();
    move_to(desk, instance, corner.x, corner.y);
}

#[test]
fn a_maximised_window_comes_back_maximised_and_keeps_its_own_place() {
    let first = desk();
    first.runtime.start();
    first.serve();
    let ladder = open(&first, "ladder");
    move_to(&first, &ladder, 300, 200);
    maximise(&first, &ladder);
    first.runtime.quit();
    first.wait(SAVED);
    // The second time, it was never at its own place.
    let second = first.again();
    second.serve();
    second.runtime.quit();
    second.wait(SAVED);
    let third = second.again();
    let requests = third.serve();
    let specs = opened(&requests).into_iter();
    let specs: Vec<_> = specs
        .map(|spec| (spec.app.as_str(), spec.maximised))
        .collect();
    let expected = [("blotter", false), ("chart", false), ("ladder", true)];
    assert_eq!(specs, expected);
    let ladder = opened(&requests).into_iter().find(|spec| spec.maximised);
    let ladder = ladder.map(|spec| (spec.spot, spec.size));
    assert_eq!(ladder, Some((OWN, Size::DEFAULT)));
}

#[test]
fn a_maximised_window_is_made_again_maximised_from_its_own_place() {
    let desk = desk();
    let chart = open(&desk, "chart");
    move_to(&desk, &chart, 300, 200);
    maximise(&desk, &chart);
    let failed = HostEvent::PageFailed {
        instance: chart.clone(),
        how: PageFailure::BrowserEnded,
    };
    desk.runtime.on_host_event(&failed).unwrap();
    desk.wait(Duration::from_secs(1));
    let requests = desk.host.take();
    let [Request::Rebuild(spec, None)] = &requests[..] else {
        panic!("{requests:?}")
    };
    assert_eq!(
        (spec.maximised, spec.spot, spec.size),
        (true, OWN, Size::DEFAULT)
    );
}

#[test]
fn windows_come_back_from_a_monitor_that_is_gone() {
    let desk = desk();
    let area = Area {
        x: 1920,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let side = Monitor {
        name: None,
        area,
        work: area,
        dpi: 96,
    };
    desk.host.plug(vec![monitor(), side]);
    open(&desk, "blotter");
    let chart = open(&desk, "chart");
    move_to(&desk, &chart, 2500, 100);
    let settle = || {
        desk.runtime.tick();
        desk.runtime.tick();
        desk.serve()
    };
    settle();
    desk.host.plug(vec![monitor()]);
    desk.runtime.tick();
    assert_eq!(desk.serve(), [], "the window system may move it first");
    desk.runtime.tick();
    let requests = desk.serve();
    let [Request::Move(moved, Spot::Corner(corner))] = &requests[..] else {
        panic!("{requests:?}")
    };
    assert_eq!((moved, corner.x), (&chart, 1920 - 1024));
    assert_eq!(settle(), []);
}
