//! What `qordia theme validate` and the runtime find in a theme, resolved on its own in each of
//! its modes.

use qordia_manifest::{Issue, Issues};
use qordia_types::theme_contract::PAIRS;

use crate::color;
use crate::error::ThemeError;
use crate::look::Mode;
use crate::package::{ThemePackage, load};
use crate::resolve::{self, Tokens};
use crate::source::ThemeSource;
use crate::value::TokenValue;

/// What a check finds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Problems that refuse the theme: tokens that do not resolve, a contract token missing or of
    /// the wrong type, two tokens with one CSS name.
    pub errors: Vec<Issue>,
    /// Problems the runtime logs and `qordia theme validate` refuses: text whose contrast is below
    /// WCAG 2.2 AA.
    pub warnings: Vec<Issue>,
}

impl Report {
    /// Its warnings, which a desk that shows the theme logs, when it has no errors.
    ///
    /// # Errors
    ///
    /// [`ThemeError`] with the errors.
    pub fn warnings_only(self) -> Result<Vec<Issue>, ThemeError> {
        let mut errors = Issues::default();
        for error in self.errors {
            errors.push(error);
        }
        Ok(errors.finish(Some(self.warnings))?)
    }
}

/// What `qordia theme validate` reports for the theme `source` holds: what [`load`] finds, or
/// when it loads, what [`check`] finds.
#[must_use]
pub fn validate(source: &dyn ThemeSource) -> Report {
    load(source).map_or_else(
        |error| Report {
            errors: error.issues().to_vec(),
            warnings: Vec::new(),
        },
        |package| check(&package),
    )
}

/// Checks `package` on its own, in light and dark, and in high contrast when it has that mode:
/// every contract token is there and of its type, and each pair of the contract has its contrast.
#[must_use]
pub fn check(package: &ThemePackage) -> Report {
    let mut errors = Issues::default();
    let mut warnings = Vec::new();
    let modes = [Mode::Light, Mode::Dark].into_iter().chain(
        package
            .modes
            .high_contrast
            .as_ref()
            .map(|_| Mode::HighContrast),
    );
    for mode in modes {
        let at = format!("{} mode", mode.name());
        let tokens = resolve::values(package.modes.tree(mode, false).clone(), &at, &mut errors);
        resolve::contract(&tokens, &at, &mut errors);
        resolve::clashes(&tokens, &at, &mut errors);
        contrast(&tokens, &at, &mut warnings);
    }
    Report {
        errors: errors.into_vec(),
        warnings,
    }
}

/// Reports each pair of the contract whose contrast is too low. A colour with alpha is laid over
/// the colour under it, and a background with alpha over `color.surface`.
fn contrast(tokens: &Tokens, at: &str, warnings: &mut Vec<Issue>) {
    let color = |path: &str| match tokens.get(path) {
        Some((_, TokenValue::Color(color))) => Some(color),
        _ => None,
    };
    let Some(surface) = color("color.surface") else {
        return;
    };
    let surface = surface.srgb();
    for pair in PAIRS {
        let (Some(text), Some(on)) = (color(pair.text), color(pair.on)) else {
            continue;
        };
        let under = color::over(on, surface);
        let ratio = color::contrast(color::over(text, under), under);
        if ratio < pair.ratio {
            let problem = format!(
                "`{}` on `{}` has a contrast of {ratio:.2}:1, below the {}:1 of WCAG 2.2 AA",
                pair.text, pair.on, pair.ratio
            );
            warnings.push(Issue::new(
                at,
                problem,
                "make one of them lighter or darker",
            ));
        }
    }
}
