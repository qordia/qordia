//! Tokens as CSS: the custom property of each, and the strings in their values.

use crate::tree::ROOT;

/// The CSS custom property of the token at `path`: `--q-` and its path, with `.` as `-` and
/// camelCase as kebab case, a group's own token (`$root`) taking the group's name. So
/// `color.textMuted` is `--q-color-text-muted`. This is the name a script sets, through the
/// CSSOM; CSS text writes it as [`variable`] does.
#[must_use]
pub fn property(path: &str) -> String {
    let mut name = String::from("--q");
    for part in path.split('.').filter(|part| *part != ROOT) {
        name.push('-');
        for c in part.chars() {
            if c.is_ascii_uppercase() {
                name.push('-');
            }
            name.push(c.to_ascii_lowercase());
        }
    }
    name
}

/// The CSS custom property of the token at `path` as CSS text writes it: its [`property`], with
/// each character a CSS name cannot hold escaped.
#[must_use]
pub fn variable(path: &str) -> String {
    escaped(&property(path))
}

/// The custom property `name` as CSS text writes it.
pub(crate) fn escaped(name: &str) -> String {
    let mut text = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            'a'..='z' | '0'..='9' | '-' | '_' => text.push(c),
            c if !c.is_ascii() => text.push(c),
            c if c.is_ascii_control() => text.push_str(&hex(c)),
            c => {
                text.push('\\');
                text.push(c);
            }
        }
    }
    text
}

/// `text` as a CSS string, in double quotes. `"` and `\` are escaped, and control characters,
/// `<` and `>` are hex escapes, so it cannot end the string, its declaration or a `<style>`
/// element it is written in.
#[must_use]
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() || matches!(c, '<' | '>') => out.push_str(&hex(c)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `c` as a CSS hex escape, which the space after it ends.
fn hex(c: char) -> String {
    format!("\\{:x} ", u32::from(c))
}
