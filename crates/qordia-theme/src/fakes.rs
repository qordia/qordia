//! Fakes for tests: a system whose look a test sets, and themes made from Qordia's default.

use std::sync::Mutex;

use qordia_core::lock;
use serde_json::Value;

use crate::error::ThemeError;
use crate::look::{SystemAppearance, SystemLook};
use crate::package::{MANIFEST_FILE, load};
use crate::source::{MemoryTheme, ThemeFile, ThemeFiles, ThemeSource};
use crate::stack::ThemeStack;
use crate::{default_files, default_theme};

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

/// Qordia's default theme's files, its manifest changed by `edit`.
pub fn default_with(edit: impl FnOnce(&mut Value)) -> MemoryTheme {
    let mut files = default_files();
    let at = ThemeFile::parse(MANIFEST_FILE).ok();
    let read = at.and_then(|at| files.read(&at, usize::MAX).ok());
    let mut manifest = read.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let manifest = manifest.get_or_insert(Value::Null);
    edit(manifest);
    files.insert(MANIFEST_FILE, manifest.to_string());
    files
}

/// The theme in `files` over Qordia's default, with those files.
///
/// # Errors
///
/// [`ThemeError`] when either theme does not load, or they do not resolve together.
pub fn stacked(files: MemoryTheme) -> Result<ThemeStack, ThemeError> {
    let package = load(&files)?;
    let stack = ThemeStack::new(default_theme()?, Some(package), None)?;
    Ok(stack.with_files(Some(ThemeFiles::new(files))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    #[cfg_attr(miri, ignore = "loads themes, slow under Miri; the test step runs it")]
    fn a_theme_made_from_the_default_stacks_over_it_with_its_files() {
        let mut files = default_with(|manifest| {
            manifest["id"] = json!("acme.brand");
            manifest["assets"] = json!({ "appIcon": "assets/app.png" });
        });
        files.insert("assets/app.png", b"app".to_vec());
        let stack = stacked(files).unwrap();
        assert_eq!(stack.package().about().id(), "acme.brand");
        let icon = stack.package().assets().app_icon.as_ref().unwrap();
        assert_eq!(stack.files().unwrap().asset(icon).unwrap(), b"app");
        let unloadable = default_with(|manifest| manifest["id"] = json!(1));
        assert!(stacked(unloadable).is_err());
    }
}
