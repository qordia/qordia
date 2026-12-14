//! Names that people give things.

use crate::limits::Limit;

/// Whether `text` is lowercase letters and digits, with the bytes of `inner` allowed inside
/// but not at either end.
#[must_use]
pub fn is_lowercase_name(text: &str, inner: &[u8]) -> bool {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    let edge = |b: Option<u8>| b.is_some_and(plain);
    edge(text.bytes().next())
        && edge(text.bytes().next_back())
        && text.bytes().all(|b| plain(b) || inner.contains(&b))
}

/// Whether `text` may be the name a desk gives a role or a session: lowercase letters, digits and
/// hyphens, within [`Limit::GivenNameLength`].
#[must_use]
pub fn is_given_name(text: &str) -> bool {
    is_lowercase_name(text, b"-") && Limit::GivenNameLength.check(text.len()).is_ok()
}
