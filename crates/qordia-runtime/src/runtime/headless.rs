//! A desk that runs headless, for scripts and services: its agent, its bridge and its extensions
//! run, and it opens no window, no screen and no layout (docs/bridge.md).

use super::Runtime;
use crate::error::RuntimeError;

impl Runtime {
    /// The runtime of a desk that runs `headless`. Its apps that open in windows cannot start, and
    /// it never opens or saves a layout, so the user's layouts stay as they were.
    #[must_use]
    pub const fn with_headless(mut self, headless: bool) -> Self {
        self.headless = headless;
        self
    }

    /// Whether the desk may open a window.
    ///
    /// # Errors
    ///
    /// [`RuntimeError::Headless`] when the desk runs headless.
    pub(super) const fn opens_windows(&self) -> Result<(), RuntimeError> {
        if self.headless {
            return Err(RuntimeError::Headless);
        }
        Ok(())
    }
}
