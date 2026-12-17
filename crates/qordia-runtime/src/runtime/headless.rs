//! A desk that runs headless, for scripts and services: its agent, its bridge and its extensions
//! run, and it opens no window, no screen and no layout (docs/bridge.md).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use super::Runtime;
use super::roles::Admitted;
use crate::error::RuntimeError;

impl Runtime {
    /// The runtime of a desk that runs `headless`. It starts no app, so an app's intents go to it
    /// only while it runs, and it never opens or saves a layout, so the user's layouts stay as
    /// they were.
    #[must_use]
    pub fn with_headless(mut self, headless: bool) -> Self {
        self.headless = headless;
        let admitted = Admitted::new(&self.manifest, &self.all_modules, BTreeSet::new(), headless);
        self.admitted = Mutex::new(Arc::new(admitted));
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
