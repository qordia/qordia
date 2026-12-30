//! What the fake window host keeps.

use super::*;
use crate::Scheme;
use qordia_core::fakes::SequentialIdGen;

/// Two windows snapped together, of which the user went to the first last.
fn two() -> (FakeWindowHost, [InstanceId; 2]) {
    let (host, ids) = (FakeWindowHost::new(), SequentialIdGen::new());
    let windows = [(); 2].map(|()| InstanceId::generate(&ids));
    let mut arrangement = Arrangement::default();
    arrangement.join(windows.clone());
    host.arrange(&arrangement, None);
    host.reports(&Request::Focus(windows[0].clone()));
    (host, windows)
}

/// How each window is that `events` tell of, in short: its size if it shows, or whether it has the
/// keyboard.
fn told(windows: &[InstanceId; 2], events: &[HostEvent]) -> Vec<String> {
    let each = events.iter().map(|event| {
        let name = if *event.instance() == windows[0] {
            "a"
        } else {
            "b"
        };
        match event {
            HostEvent::Minimised(_) => format!("{name} minimised"),
            HostEvent::Placed {
                maximised: true, ..
            } => format!("{name} maximised"),
            HostEvent::Placed { size, .. } => format!("{name} {}", size.width()),
            HostEvent::Focused { focused, .. } => format!("{name} focused {focused}"),
            other => format!("{other:?}"),
        }
    });
    each.collect()
}

#[test]
fn a_group_is_minimised_and_comes_back_as_one_and_a_maximised_window_alone() {
    let (host, windows) = two();
    let a = &windows[0];
    let press = |button| told(&windows, &host.reports(&Request::Press(a.clone(), button)));
    let resized = host.reports(&Request::Resize(a.clone(), Size::MIN));
    assert_eq!(told(&windows, &resized), ["a 200"]);
    let maximised = ["a maximised", "a focused true"];
    assert_eq!(press(TitleButton::Maximise), maximised);
    let both = ["a minimised", "b minimised", "a focused false"];
    assert_eq!(press(TitleButton::Minimise), both);
    let back = ["a maximised", "b 1024", "a focused true"];
    assert_eq!(press(TitleButton::Restore), back);
    assert_eq!(press(TitleButton::Restore), ["a 200", "a focused true"]);
}

#[test]
fn a_window_that_is_focused_comes_back_and_one_that_is_moved_is_not_maximised() {
    let (host, windows) = two();
    let [a, b] = &windows;
    let does = |request| told(&windows, &host.reports(&request));
    does(Request::Press(a.clone(), TitleButton::Minimise));
    let size = Size::MIN;
    assert_eq!(does(Request::Resize(b.clone(), size)), ["b minimised"]);
    let back = ["b 200", "a 1024", "b focused true"];
    assert_eq!(does(Request::Focus(b.clone())), back);
    let other = ["b focused false", "a focused true"];
    assert_eq!(does(Request::Focus(a.clone())), other);
    does(Request::Press(a.clone(), TitleButton::Maximise));
    let area = Area::of(maximised().0, size);
    let laid_out = vec![(a.clone(), area), (b.clone(), area)];
    assert_eq!(does(Request::LayOut(laid_out)), ["b 200"]);
    let moved = Request::Move(a.clone(), Spot::Corner(maximised().0));
    assert_eq!(does(moved), ["a 1024"]);
}

#[test]
fn records_requests_until_told_to_refuse() {
    let host = FakeWindowHost::new();
    let instance = InstanceId::generate(&SequentialIdGen::new());
    host.focus(&instance).unwrap();
    host.close(&instance).unwrap();
    assert_eq!(
        host.requests(),
        [
            Request::Focus(instance.clone()),
            Request::Close(instance.clone())
        ]
    );
    assert_eq!(host.frame(), Frame::default());
    let dark = Frame {
        scheme: Scheme::Dark,
        ..Frame::default()
    };
    host.set_frame(dark);
    assert_eq!(host.frame(), dark);
    host.set_tray_icon(Some(b"png".to_vec()));
    host.set_tray_icon(None);
    assert_eq!(host.tray_icons(), [Some(b"png".to_vec()), None]);
    assert_eq!(host.tray_icons(), Vec::<Option<Vec<u8>>>::new());
    host.show_splash(true);
    host.show_splash(false);
    assert_eq!(host.splashes(), [true, false]);
    assert_eq!(host.splashes(), Vec::<bool>::new());
    assert!(host.snaps());
    host.snap_none();
    assert!(!host.snaps());
    let refusal = HostError::Failed("closing down".to_owned());
    host.refuse_with(refusal.clone());
    assert_eq!(host.close(&instance), Err(refusal));
    assert_eq!(host.take().len(), 2);
    assert_eq!(host.requests(), []);
}
