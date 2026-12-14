//! The computer's clock.

use std::time::UNIX_EPOCH;

use qordia_core::{Clock, Timestamp};

/// The system's wall clock. A time before 1970 reads as 1970.
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Timestamp {
        Timestamp::EPOCH.saturating_add(UNIX_EPOCH.elapsed().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_reads_the_present() {
        // Later than 2024-01-01.
        assert!(SystemClock.now().as_millis() > 1_704_067_200_000);
    }
}
