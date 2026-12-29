//! What the fake window host keeps.

use super::*;
use crate::Scheme;
use qordia_core::fakes::SequentialIdGen;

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
