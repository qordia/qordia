//! The layers of a desk's theme, owned, as a running desk keeps them.

use crate::error::ThemeError;
use crate::look::{Mode, SystemLook};
use crate::package::ThemePackage;
use crate::resolve::{Layers, resolve};
use crate::source::ThemeFiles;
use crate::tree::TokenTree;
use qordia_core::Srgb8;

/// The default theme, the theme package over it and the desk's tokens over both, which resolve in
/// every mode.
#[derive(Clone, Debug)]
pub struct ThemeStack {
    default: ThemePackage,
    package: Option<ThemePackage>,
    desk: Option<TokenTree>,
    files: Option<ThemeFiles>,
}

impl ThemeStack {
    /// `package` over `default`, and `desk` over both, once they resolve in light, dark and high
    /// contrast, with and without an accent of the system's, so that whatever the system asks
    /// for later, the desk has a theme to show.
    ///
    /// # Errors
    ///
    /// [`ThemeError`] with the problems of the first mode that does not resolve.
    pub fn new(
        default: ThemePackage,
        package: Option<ThemePackage>,
        desk: Option<TokenTree>,
    ) -> Result<Self, ThemeError> {
        let stack = Self {
            default,
            package,
            desk,
            files: None,
        };
        // Dark too, which a theme without high-contrast tokens shows under high contrast.
        let accented = SystemLook {
            dark: true,
            accent: vec![Srgb8::BLACK, Srgb8::WHITE],
            ..SystemLook::default()
        };
        for look in [SystemLook::default(), accented] {
            for mode in Mode::ALL {
                resolve(&stack.layers(), mode, &look)?;
            }
        }
        Ok(stack)
    }

    /// The built-in default theme alone, unchecked, as a test checks it resolves in every mode.
    #[must_use]
    pub const fn plain(default: ThemePackage) -> Self {
        Self {
            default,
            package: None,
            desk: None,
            files: None,
        }
    }

    /// The stack, its package's assets read from `files`, if it has any.
    #[must_use]
    pub fn with_files(mut self, files: Option<ThemeFiles>) -> Self {
        self.files = files;
        self
    }

    /// The files its package's assets are read from, if they can be.
    #[must_use]
    pub const fn files(&self) -> Option<&ThemeFiles> {
        self.files.as_ref()
    }

    /// Its layers.
    #[must_use]
    pub fn layers(&self) -> Layers<'_> {
        Layers {
            package: self.package.as_ref(),
            desk: self.desk.as_ref(),
            ..Layers::new(&self.default)
        }
    }

    /// The package whose name and assets the desk shows: the theme's, else the default.
    #[must_use]
    pub fn package(&self) -> &ThemePackage {
        self.package.as_ref().unwrap_or(&self.default)
    }
}
