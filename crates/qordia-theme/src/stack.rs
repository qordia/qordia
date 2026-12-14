//! The layers of a desk's theme, owned, as a running desk keeps them.

use std::collections::BTreeMap;

use crate::assets::Font;
use crate::error::ThemeError;
use crate::look::{Mode, SystemLook};
use crate::package::ThemePackage;
use crate::resolve::{Layers, Resolved, resolve};
use crate::source::ThemeFiles;
use crate::tree::TokenTree;
use qordia_core::Srgb8;

/// A font the desk gives its pages: one of its theme's, under a family of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Face<'a> {
    /// The family pages know it by: the theme's, then the theme's id, such as
    /// `Acme Sans (acme.brand)`, so that a page's own faces of the theme's family never change.
    pub family: String,
    /// The font.
    pub font: &'a Font,
}

/// The default theme, the theme package over it and the desk's tokens over both, which resolve in
/// every mode.
#[derive(Clone, Debug)]
pub struct ThemeStack {
    default: ThemePackage,
    package: Option<ThemePackage>,
    desk: Option<TokenTree>,
    team: Option<TokenTree>,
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
            team: None,
            files: None,
        };
        stack.checked()
    }

    /// The stack with the team's tokens over the desk's and any of the team's it has, once it
    /// resolves as [`Self::new`] checks.
    ///
    /// # Errors
    ///
    /// [`ThemeError`] with the problems of the first mode that does not resolve.
    pub fn with_team(mut self, team: &TokenTree) -> Result<Self, ThemeError> {
        self.team.get_or_insert_default().merge(team);
        self.checked()
    }

    /// The stack, once it resolves in every mode, with and without an accent of the system's.
    fn checked(self) -> Result<Self, ThemeError> {
        // Dark too, which a theme without high-contrast tokens shows under high contrast.
        let accented = SystemLook {
            dark: true,
            accent: vec![Srgb8::BLACK, Srgb8::WHITE],
            ..SystemLook::default()
        };
        for look in [SystemLook::default(), accented] {
            for mode in Mode::ALL {
                resolve(&self.layers(), mode, &look)?;
            }
        }
        Ok(self)
    }

    /// The built-in default theme alone, unchecked, as a test checks it resolves in every mode.
    #[must_use]
    pub const fn plain(default: ThemePackage) -> Self {
        Self {
            default,
            package: None,
            desk: None,
            team: None,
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
            team: self.team.as_ref(),
            ..Layers::new(&self.default)
        }
    }

    /// The package whose name and assets the desk shows: the theme's, else the default.
    #[must_use]
    pub fn package(&self) -> &ThemePackage {
        self.package.as_ref().unwrap_or(&self.default)
    }

    /// The fonts the desk gives its pages: its package's, when it can read their files.
    #[must_use]
    pub fn faces(&self) -> Vec<Face<'_>> {
        if self.files.is_none() {
            return Vec::new();
        }
        let package = self.package();
        let faces = package.assets().fonts.iter().map(|font| Face {
            family: format!("{} ({})", font.family, package.about().id()),
            font,
        });
        faces.collect()
    }

    /// Its tokens in `mode` for `look`, with each family of [`Self::faces`] after the name pages
    /// know it by, which goes before it.
    ///
    /// # Errors
    ///
    /// [`ThemeError`] when its layers do not resolve there.
    pub fn resolve(&self, mode: Mode, look: &SystemLook) -> Result<Resolved, ThemeError> {
        let faces = self.faces().into_iter();
        let renamed: BTreeMap<String, String> = faces
            .map(|face| (face.font.family.to_ascii_lowercase(), face.family))
            .collect();
        Ok(resolve(&self.layers(), mode, look)?.renamed(&renamed))
    }
}
