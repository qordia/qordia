//! npm package names, and the files in packages that a module names.

use crate::place::is_plain_path;

/// npm's own cap on a package name, in bytes.
const PACKAGE_NAME_BYTES: usize = 214;

/// The npm package, and the file in it, that `raw` names, such as `@acme/pricer-win32-x64` and
/// `bin/pricer.exe` in `@acme/pricer-win32-x64/bin/pricer.exe`.
#[must_use]
pub fn package_file(raw: &str) -> Option<(&str, &str)> {
    let (cut, _) = raw
        .match_indices('/')
        .nth(usize::from(raw.starts_with('@')))?;
    let (package, path) = raw.split_at_checked(cut)?;
    let path = path.strip_prefix('/')?;
    (is_package_name(package) && is_plain_path(path)).then_some((package, path))
}

/// An npm package name, `name` or `@scope/name`: lowercase letters, digits, `-`, `.`, `_` and
/// `~`, with no part starting with `.` or `_`.
pub(crate) fn is_package_name(raw: &str) -> bool {
    let part = |p: &str| {
        let allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-._~".contains(&b);
        !p.is_empty() && !p.starts_with(['.', '_']) && p.bytes().all(allowed)
    };
    let name = match raw.strip_prefix('@') {
        Some(scoped) => scoped
            .split_once('/')
            .and_then(|(scope, name)| part(scope).then_some(name)),
        None => Some(raw),
    };
    raw.len() <= PACKAGE_NAME_BYTES && name.is_some_and(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_name_is_as_long_as_npm_allows() {
        let long = "a".repeat(PACKAGE_NAME_BYTES);
        assert!(is_package_name(&long));
        assert!(!is_package_name(&format!("{long}a")));
    }

    #[test]
    fn a_file_in_a_package_is_named_after_the_package() {
        let file = package_file("@acme/pricer-win32-x64/bin/pricer.exe");
        assert_eq!(file, Some(("@acme/pricer-win32-x64", "bin/pricer.exe")));
        assert_eq!(package_file("pricer/main.js"), Some(("pricer", "main.js")));
        assert_eq!(package_file("@acme/pricer"), None);
        assert_eq!(package_file("@acme/pricer/"), None);
    }
}
