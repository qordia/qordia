//! The locale the user asks the system's apps to show, which the desk shows unless the user picks
//! another.

use qordia_strings::Locale;

/// The locale the system shows, if known: the first of the user's languages on Windows and macOS,
/// and elsewhere the first that `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` or `LANG` names.
#[must_use]
pub fn system_locale() -> Option<Locale> {
    let found = sys_locale::get_locale();
    let locale = found.as_deref().and_then(|tag| Locale::parse(tag).ok());
    if locale.is_none() {
        tracing::info!(
            ?found,
            "the system's locale is not known, so the desk shows English"
        );
    }
    locale
}
