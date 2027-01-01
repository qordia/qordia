//! Waiting for what another program does, for tests.

use core::time::Duration;
use std::time::Instant;

pub(crate) fn wait_until(mut is: impl FnMut() -> bool) {
    let from = Instant::now();
    while !is() {
        assert!(from.elapsed() < Duration::from_secs(20), "it never was");
        std::thread::sleep(Duration::from_millis(20));
    }
}
