//! A token document, flattened: every token and group by its path, read with a bounded work-list.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, within};
use serde_json::{Map, Value as Json};

use crate::alias;
use crate::error::ThemeError;
use crate::value::TokenType;

/// The name of a group's own token.
pub(crate) const ROOT: &str = "$root";

/// A token as written: its value, aliases and all, and its own type.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub(crate) value: Json,
    pub(crate) kind: Option<TokenType>,
}

/// What a group says of what it holds: their type, and the group it extends.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Group {
    pub(crate) kind: Option<TokenType>,
    pub(crate) extends: Option<String>,
}

/// Tokens and groups by path, such as `color.text`, the top group being `""`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TokenTree {
    pub(crate) tokens: BTreeMap<String, Token>,
    pub(crate) groups: BTreeMap<String, Group>,
}

impl TokenTree {
    /// Reads a token document of the design tokens format. `at` names it in problems: a file,
    /// such as `tokens/brand.tokens.json`, or a field, such as `theme.overrides`.
    ///
    /// # Errors
    ///
    /// [`ThemeError`] with each problem found, such as a name the format does not allow, a
    /// token inside a token, or more than [`Limit::ThemeTokens`] tokens or groups.
    pub fn parse(document: &Json, at: &str) -> Result<Self, ThemeError> {
        let mut issues = Issues::default();
        let Some(top) = document.as_object() else {
            let fix = "write an object of groups and tokens";
            return Err(Issue::new(at, "a token document is a JSON object", fix).into());
        };
        let mut tree = Self::default();
        let mut stack: Vec<(String, &Map<String, Json>, usize)> = vec![(String::new(), top, 0)];
        for _ in 0..=Limit::ThemeTokens.max() {
            let Some((path, object, depth)) = stack.pop() else {
                break;
            };
            let group = group(object, &place(at, &path), path.is_empty(), &mut issues);
            let members = object
                .iter()
                .filter(|(name, _)| !name.starts_with('$') || *name == ROOT);
            for (name, value) in members {
                let inner = tree.member(&path, name, value, depth, at, &mut issues);
                stack.extend(inner.map(|(child, inner)| (child, inner, depth + 1)));
            }
            tree.groups.insert(path, group);
        }
        within(
            at,
            tree.tokens.len(),
            Limit::ThemeTokens,
            TOO_MANY,
            &mut issues,
        );
        // The top group is not counted; the groups left on the stack are past the limit.
        let groups = (tree.groups.len() + stack.len()).saturating_sub(1);
        within(
            at,
            groups,
            Limit::ThemeTokens,
            "use fewer groups",
            &mut issues,
        );
        issues.finish(Some(tree)).map_err(ThemeError::from)
    }

    /// Reads `name` of the group at `path`, `depth` groups down: a token, which it adds, or a
    /// group, which it gives back to walk.
    fn member<'v>(
        &mut self,
        path: &str,
        name: &str,
        value: &'v Json,
        depth: usize,
        at: &str,
        issues: &mut Issues,
    ) -> Option<(String, &'v Map<String, Json>)> {
        let child = join(path, name);
        let here = place(at, &child);
        if name != ROOT && !is_name(name) {
            let fix = "rename it: a name has no `{`, `}` or `.`, and does not start with `$`";
            issues.push(Issue::new(
                here,
                format!("`{name}` is not a token name"),
                fix,
            ));
            return None;
        }
        let object = value.as_object();
        if let Some(token) = object.filter(|v| v.contains_key("$value")) {
            self.add_token(child, token, &here, issues);
            return None;
        }
        let Some(inner) = object.filter(|_| name != ROOT) else {
            let fix = "give a token a `$value`, and a group an object of tokens";
            issues.push(Issue::new(here, "it is neither a token nor a group", fix));
            return None;
        };
        let fix = "nest groups less deeply";
        within(&here, depth + 2, Limit::TokenDepth, fix, issues).then_some((child, inner))
    }

    fn add_token(
        &mut self,
        path: String,
        token: &Map<String, Json>,
        at: &str,
        issues: &mut Issues,
    ) {
        let mut kind = None;
        for (key, value) in token {
            let field = format!("{at}.{key}");
            match key.as_str() {
                "$value" => alias::check_value(value, &field, issues),
                "$type" => kind = token_type(value, &field, issues),
                _ => property(key, value, &field, issues),
            }
        }
        let value = token.get("$value").cloned().unwrap_or(Json::Null);
        self.tokens.insert(path, Token { value, kind });
    }

    /// Adds `later` over this tree: each of its tokens replaces whatever this tree has at its path,
    /// below it or at a group above it, and its groups' type and `$extends` replace theirs.
    pub(crate) fn merge(&mut self, later: &Self) {
        for (path, group) in &later.groups {
            self.clear_above(path);
            let mine = self.groups.entry(path.clone()).or_default();
            mine.kind = group.kind.or(mine.kind);
            if group.extends.is_some() {
                mine.extends.clone_from(&group.extends);
            }
        }
        for (path, token) in &later.tokens {
            self.clear_above(path);
            remove_below(&mut self.tokens, path);
            remove_below(&mut self.groups, path);
            self.groups.remove(path);
            self.tokens.insert(path.clone(), token.clone());
        }
        debug_assert!(self.tokens.keys().all(|p| !self.groups.contains_key(p)));
    }

    /// Reports, and gives false, when the tree holds more than [`Limit::ThemeTokens`] tokens, or
    /// groups besides the top one.
    pub(crate) fn within(&self, at: &str, issues: &mut Issues) -> bool {
        let groups = self.groups.len().saturating_sub(1);
        within(at, self.tokens.len(), Limit::ThemeTokens, TOO_MANY, issues)
            && within(at, groups, Limit::ThemeTokens, "use fewer groups", issues)
    }

    /// Removes the tokens at `path` and above it, where `path` is to hold a group or a token.
    fn clear_above(&mut self, path: &str) {
        let mut end = 0;
        for part in path.split('.') {
            end += part.len();
            self.tokens.remove(path.get(..end).unwrap_or(path));
            end += 1;
        }
    }

    /// The type of the nearest group around `path` that has one.
    pub(crate) fn group_type(&self, path: &str) -> Option<TokenType> {
        let mut around = path;
        for _ in 0..=Limit::TokenDepth.max() {
            around = around.rsplit_once('.').map_or("", |(parent, _)| parent);
            if let Some(kind) = self.groups.get(around).and_then(|g| g.kind) {
                return Some(kind);
            }
            if around.is_empty() {
                break;
            }
        }
        None
    }
}

const TOO_MANY: &str = "split the theme's tokens, or use fewer";

/// Removes the entries of `map` below `path`.
fn remove_below<V>(map: &mut BTreeMap<String, V>, path: &str) {
    let inner: Vec<String> = map.range(below(path)).map(|(p, _)| p.clone()).collect();
    for path in inner {
        map.remove(&path);
    }
}

/// A group's own properties, each checked.
fn group(object: &Map<String, Json>, at: &str, top: bool, issues: &mut Issues) -> Group {
    let mut group = Group::default();
    for (key, value) in object
        .iter()
        .filter(|(k, _)| k.starts_with('$') && *k != ROOT)
    {
        let field = format!("{at}.{key}");
        match key.as_str() {
            "$type" => group.kind = token_type(value, &field, issues),
            "$extends" if !top => group.extends = alias::target(value, &field, issues),
            "$schema" if top => {}
            _ => property(key, value, &field, issues),
        }
    }
    group
}

/// Checks a property both tokens and groups may have.
fn property(key: &str, value: &Json, at: &str, issues: &mut Issues) {
    let fine = match key {
        "$description" => value.is_string(),
        "$deprecated" => value.is_string() || value.is_boolean(),
        "$extensions" => value.is_object(),
        _ => {
            let fix = "remove it, or keep data of your own in `$extensions`";
            issues.push(Issue::new(
                at,
                format!("the format has no `{key}` here"),
                fix,
            ));
            return;
        }
    };
    if !fine {
        let fix = "make `$description` a string, `$deprecated` true, false or a string, and `$extensions` an object";
        issues.push(Issue::new(at, format!("`{key}` has the wrong type"), fix));
    }
}

fn token_type(value: &Json, at: &str, issues: &mut Issues) -> Option<TokenType> {
    let kind = value.as_str().and_then(TokenType::parse);
    if kind.is_none() {
        let fix = "use a type of the format, such as `color`, `dimension` or `shadow`";
        issues.push(Issue::new(at, format!("{value} is not a token type"), fix));
    }
    kind
}

/// Whether the format allows `name` for a token or group.
fn is_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('$')
        && !name
            .chars()
            .any(|c| matches!(c, '{' | '}' | '.') || c.is_control())
}

/// The paths inside the group at `path`, as a range of keys.
pub(crate) fn below(path: &str) -> core::ops::Range<String> {
    // `/` follows `.` in ASCII, so every path that starts with `path.` sorts in this range.
    format!("{path}.")..format!("{path}/")
}

/// `name` inside the group at `path`.
fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_owned()
    } else {
        format!("{path}.{name}")
    }
}

/// Where `path` is in the document `at`, for a problem: `field.path` in a field of a manifest,
/// such as `theme.overrides`, else `at#path`, as in a file or a mode.
pub(crate) fn place(at: &str, path: &str) -> String {
    let file = std::path::Path::new(at)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"));
    match (path.is_empty(), at.contains('.') && !file) {
        (true, _) => at.to_owned(),
        (false, true) => format!("{at}.{path}"),
        (false, false) => format!("{at}#{path}"),
    }
}

#[cfg(test)]
mod tests;
