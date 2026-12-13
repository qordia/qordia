//! The splash the desk shows while it starts, until the user has something else to look at.

use core::time::Duration;

use qordia_core::lock;
use qordia_modules::Slot;

use super::Runtime;
use super::slots::Own;

/// The longest the splash shows, as when the layout waits for a sync that does not come.
const SPLASH_LIMIT: Duration = Duration::from_secs(10);

impl Runtime {
    /// Shows the splash, the `splash` module's or else the theme's, until the first layout shows
    /// a window or opens none, sign-in shows, or [`SPLASH_LIMIT`] passes.
    pub(super) fn show_splash(&self) {
        *lock(&self.splash) = Some(self.ports.clock.now());
        self.show_screen(Slot::Splash, Own::Show);
    }

    /// Closes the splash once the desk shows something else: no layout waits, and a window of
    /// the desk is open or none is still opening.
    pub(super) fn check_splash(&self) {
        if lock(&self.splash).is_none() || self.is_layout_due() {
            return;
        }
        let shown = {
            let registry = self.registry();
            registry.is_settled() || registry.open_windows().next().is_some()
        };
        if shown {
            self.end_splash();
        }
    }

    /// Closes the splash, if it shows.
    pub(super) fn end_splash(&self) {
        if lock(&self.splash).take().is_some() {
            self.hide_screen(Slot::Splash);
        }
    }

    /// Closes the splash once it has shown for [`SPLASH_LIMIT`].
    pub(super) fn splash_tick(&self) {
        let now = self.ports.clock.now();
        let since = *lock(&self.splash);
        if since.is_some_and(|since| now.saturating_since(since) >= SPLASH_LIMIT) {
            self.end_splash();
        }
    }
}
