//! Where a theme's files come from: the [`ThemeSource`] port, and [`MemoryTheme`], which holds
//! them in memory.

use core::fmt;
use std::collections::BTreeMap;
use std::sync::Arc;

use qordia_core::Limit;
use qordia_manifest::is_plain_name;

/// A file of a theme: its path from the folder of `qordia-theme.json`, with `/` between parts,
/// each a plain name on every system (see [`is_plain_name`]), at most [`Limit::BundlePathBytes`]
/// bytes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThemeFile(String);

impl ThemeFile {
    /// Checks a path.
    ///
    /// # Errors
    ///
    /// Why `path` is not a file of a theme, for people.
    pub fn parse(path: &str) -> Result<Self, String> {
        let fine =
            Limit::BundlePathBytes.check(path.len()).is_ok() && path.split('/').all(is_plain_name);
        if fine {
            Ok(Self(path.to_owned()))
        } else {
            Err(format!(
                "`{path}` is not a path inside the package, such as `assets/logo.svg`"
            ))
        }
    }

    /// The path.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The file's extension in lowercase, or `""` when it has none.
    #[must_use]
    pub fn extension(&self) -> String {
        let name = self.name();
        name.rsplit_once('.')
            .filter(|(stem, _)| !stem.is_empty())
            .map_or_else(String::new, |(_, extension)| extension.to_ascii_lowercase())
    }

    /// The last part of the path.
    #[must_use]
    pub fn name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }

    /// The file `relative` names from this file's folder, as a `$ref` does: `./` and `..` are
    /// allowed, as long as the path stays inside the theme.
    pub(crate) fn sibling(&self, relative: &str) -> Result<Self, String> {
        let mut parts: Vec<&str> = self.0.split('/').collect();
        parts.pop();
        for part in relative.split('/') {
            match part {
                "." => {}
                ".." if parts.pop().is_some() => {}
                _ if part == ".." || part.is_empty() => {
                    return Err(format!("`{relative}` leads outside the theme"));
                }
                _ => parts.push(part),
            }
        }
        Self::parse(&parts.join("/"))
    }
}

impl fmt::Display for ThemeFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A file as its source lists it: its path from the folder of `qordia-theme.json`, with `/`
/// between parts, and its size. [`load`](crate::load) refuses a path no theme may hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// The path.
    pub path: String,
    /// Its size, in bytes.
    pub bytes: u64,
}

/// Why a theme's file could not be read.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SourceError {
    /// The theme has no such file.
    #[error("there is no such file")]
    Missing,
    /// The file, or the list of files, is larger than allowed.
    #[error("it is too large")]
    TooLarge,
    /// The file could not be read.
    #[error("{0}")]
    Unreadable(String),
}

/// Where a theme's files come from: a folder, or memory. Port.
pub trait ThemeSource {
    /// Every file of the theme, with its size.
    ///
    /// # Errors
    ///
    /// [`SourceError::TooLarge`] when it has more than `max` files, or why they cannot be listed.
    fn list(&self, max: usize) -> Result<Vec<Listed>, SourceError>;

    /// The bytes of `file`.
    ///
    /// # Errors
    ///
    /// [`SourceError::TooLarge`] when it is larger than `max` bytes, or why it cannot be read.
    fn read(&self, file: &ThemeFile, max: usize) -> Result<Vec<u8>, SourceError>;
}

/// A theme's files once it has loaded, shared, to read its assets from.
#[derive(Clone)]
pub struct ThemeFiles(Arc<dyn ThemeSource + Send + Sync>);

impl ThemeFiles {
    /// The files `source` holds.
    #[must_use]
    pub fn new(source: impl ThemeSource + Send + Sync + 'static) -> Self {
        Self(Arc::new(source))
    }

    /// The bytes of the asset `file`.
    ///
    /// # Errors
    ///
    /// [`SourceError::TooLarge`] past [`Limit::ThemeAssetBytes`], or why it cannot be read.
    pub fn asset(&self, file: &ThemeFile) -> Result<Vec<u8>, SourceError> {
        self.0.read(file, Limit::ThemeAssetBytes.max())
    }
}

impl fmt::Debug for ThemeFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ThemeFiles")
    }
}

/// A theme in memory, such as the default theme built into the runtime: each file by its path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryTheme(BTreeMap<String, Vec<u8>>);

impl MemoryTheme {
    /// Adds the file at `path`, or replaces it.
    pub fn insert(&mut self, path: impl Into<String>, bytes: impl Into<Vec<u8>>) {
        self.0.insert(path.into(), bytes.into());
    }
}

impl ThemeSource for MemoryTheme {
    fn list(&self, max: usize) -> Result<Vec<Listed>, SourceError> {
        if self.0.len() > max {
            return Err(SourceError::TooLarge);
        }
        let listed = self.0.iter().map(|(path, bytes)| Listed {
            path: path.clone(),
            bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        });
        Ok(listed.collect())
    }

    fn read(&self, file: &ThemeFile, max: usize) -> Result<Vec<u8>, SourceError> {
        let bytes = self.0.get(file.as_str()).ok_or(SourceError::Missing)?;
        if bytes.len() > max {
            return Err(SourceError::TooLarge);
        }
        Ok(bytes.clone())
    }
}

#[cfg(test)]
mod tests;
