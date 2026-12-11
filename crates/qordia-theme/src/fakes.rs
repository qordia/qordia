//! A fake of the system's look, for tests.

use std::sync::Mutex;

use qordia_core::lock;

use crate::look::{SystemAppearance, SystemLook};

/// A system whose look a test sets.
#[derive(Debug, Default)]
pub struct SetLook(Mutex<SystemLook>);

impl SetLook {
    /// The system asks for `look` from now on.
    pub fn set(&self, look: SystemLook) {
        *lock(&self.0) = look;
    }
}

impl SystemAppearance for SetLook {
    fn look(&self) -> SystemLook {
        lock(&self.0).clone()
    }
}
