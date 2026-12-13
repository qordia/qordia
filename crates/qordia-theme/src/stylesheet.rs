//! A theme as a stylesheet, for pages the desk gives no tokens to.

use core::fmt::Write as _;
use std::collections::BTreeMap;

use crate::css;
use crate::error::ThemeError;
use crate::look::{ModeChoice, SystemLook, mode};
use crate::resolve::{Layers, Resolved, resolve};

/// What a page's system may ask for, as media features. A case is a set of them, as bits.
const FEATURES: [&str; 3] = [
    "(prefers-color-scheme: dark)",
    "(forced-colors: active)",
    "(prefers-reduced-motion: reduce)",
];
const DARK: usize = 1;
const FORCED: usize = 2;
const STILL: usize = 4;

/// `layers` as one stylesheet in the cascade layer `qordia.defaults`, below every rule of a
/// page: the light tokens on `:root`, then a rule for each mix of a dark system, forced colours
/// and less motion, under its media queries, with what differs there from the rules before it.
/// A mix's rule follows the rules of the mixes it holds, so whatever the system asks for, a page
/// gets the tokens a desk would give.
///
/// # Errors
///
/// [`ThemeError`] when `layers` do not resolve for one of the mixes.
pub fn stylesheet(layers: &Layers<'_>) -> Result<String, ThemeError> {
    let mut shown: Vec<Resolved> = Vec::with_capacity(1 << FEATURES.len());
    for case in 0..STILL {
        let look = SystemLook {
            dark: case & DARK != 0,
            high_contrast: case & FORCED != 0,
            ..SystemLook::default()
        };
        shown.push(resolve(layers, mode(ModeChoice::System, &look), &look)?);
    }
    let still: Vec<Resolved> = shown.iter().map(|r| r.clone().still()).collect();
    shown.extend(still);
    let mut cases: Vec<usize> = (0..shown.len()).collect();
    cases.sort_by_key(|case| case.count_ones());
    let mut rules: Vec<(usize, BTreeMap<String, String>)> = Vec::with_capacity(shown.len());
    let mut css = String::from("@layer qordia.defaults {\n");
    for case in cases {
        let mut before = BTreeMap::new();
        for (_, tokens) in rules.iter().filter(|(rule, _)| rule & case == *rule) {
            before.extend(
                tokens
                    .iter()
                    .map(|(path, value)| (path.as_str(), value.as_str())),
            );
        }
        let wanted = shown.get(case).map(Resolved::tokens).unwrap_or_default();
        let changed: BTreeMap<String, String> = wanted
            .into_iter()
            .filter(|(path, value)| before.get(path.as_str()) != Some(&value.as_str()))
            .collect();
        css.push_str(&rule(case, &changed));
        rules.push((case, changed));
    }
    css.push_str("}\n");
    Ok(css)
}

/// The `:root` rule that declares `tokens` for `case`; nothing when there are none.
fn rule(case: usize, tokens: &BTreeMap<String, String>) -> String {
    if tokens.is_empty() {
        return String::new();
    }
    let features = FEATURES.iter().enumerate();
    let query: Vec<&str> = features
        .filter(|(bit, _)| case & (1 << bit) != 0)
        .map(|(_, feature)| *feature)
        .collect();
    let indent = if query.is_empty() { "    " } else { "      " };
    let mut lines = String::new();
    for (path, value) in tokens {
        let _written = writeln!(lines, "{indent}{}: {value};", css::variable(path));
    }
    if query.is_empty() {
        format!("  :root {{\n{lines}  }}\n")
    } else {
        let query = query.join(" and ");
        format!("  @media {query} {{\n    :root {{\n{lines}    }}\n  }}\n")
    }
}
