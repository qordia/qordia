//! Why a theme was refused.

use core::fmt;

use qordia_core::{Classify, ErrorCode};
use qordia_manifest::{Issue, ManifestError};

/// Why a theme, or a token document, was refused: between 1 and
/// [`qordia_core::Limit::ManifestIssues`] problems, each with where it is and a fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeError(ManifestError);

impl ThemeError {
    /// The problems, in the order they were found.
    #[must_use]
    pub fn issues(&self) -> &[Issue] {
        self.0.issues()
    }
}

impl From<ManifestError> for ThemeError {
    fn from(error: ManifestError) -> Self {
        Self(error)
    }
}

impl From<Issue> for ThemeError {
    fn from(issue: Issue) -> Self {
        Self(ManifestError::from(issue))
    }
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.write_as(f, "the theme")
    }
}

impl std::error::Error for ThemeError {}

impl Classify for ThemeError {
    fn code(&self) -> ErrorCode {
        ErrorCode::InvalidInput
    }
}

#[cfg(test)]
mod tests;
