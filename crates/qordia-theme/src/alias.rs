//! Aliases: `{group.token}` in a token's value, whole or inside a composite value. Resolving them
//! also settles each token's type, in one bounded depth-first walk whose stack is the alias chain.

use std::collections::{BTreeMap, BTreeSet};

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues};
use serde_json::Value as Json;

use crate::tree::{Token, TokenTree, place};
use crate::value::TokenType;

/// A token with its aliases replaced and its type settled.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settled {
    pub(crate) kind: TokenType,
    pub(crate) value: Json,
    /// The most aliases followed to reach its value.
    depth: usize,
    /// The JSON values its value holds, itself included.
    size: usize,
}

/// The path an alias names: `{color.text}` names `color.text`.
pub(crate) fn alias(text: &str) -> Option<&str> {
    text.strip_prefix('{')?
        .strip_suffix('}')
        .filter(|path| !path.is_empty())
}

/// The group a `$extends` names, which is written as an alias.
pub(crate) fn target(value: &Json, at: &str, issues: &mut Issues) -> Option<String> {
    let path = value.as_str().and_then(alias);
    if path.is_none() {
        issues.push(Issue::new(
            at,
            "`$extends` names a group",
            "write it as `{group.name}`",
        ));
    }
    path.map(str::to_owned)
}

/// Reports a token's value that holds more than [`Limit::ThemeTokens`] JSON values, or a JSON
/// Pointer `$ref`: Qordia takes aliases instead. Every value is checked so as it is read, so
/// walks of it later always finish.
pub(crate) fn check_value(value: &Json, at: &str, issues: &mut Issues) {
    let Some(nodes) = nodes(value) else {
        let problem = format!("it holds more than {} values", Limit::ThemeTokens.max());
        issues.push(Issue::new(at, problem, "split the value into tokens"));
        return;
    };
    if nodes.iter().any(|node| node.get("$ref").is_some()) {
        let fix = "refer to a whole token with an alias such as `{color.text}`";
        issues.push(Issue::new(
            at,
            "a `$ref` inside a token's value is not supported",
            fix,
        ));
    }
}

/// `value` and every value inside it, in the order written, or `None` when there are more than
/// [`Limit::ThemeTokens`].
fn nodes(value: &Json) -> Option<Vec<&Json>> {
    let mut stack = vec![value];
    let mut nodes = Vec::new();
    for _ in 0..Limit::ThemeTokens.max() {
        let Some(item) = stack.pop() else {
            return Some(nodes);
        };
        nodes.push(item);
        match item {
            Json::Array(items) => stack.extend(items.iter().rev()),
            Json::Object(fields) => stack.extend(fields.values().rev()),
            _ => {}
        }
    }
    stack.is_empty().then_some(nodes)
}

/// The paths the aliases in `value` name, in the order written.
fn aliases(value: &Json) -> impl Iterator<Item = &str> {
    let nodes = nodes(value).unwrap_or_default();
    nodes
        .into_iter()
        .filter_map(|node| node.as_str().and_then(alias))
}

/// How many aliases deep `value` goes, and how many JSON values it holds with its aliases
/// replaced by the values of the tokens they name, which are settled.
fn measure(value: &Json, settled: &BTreeMap<String, Settled>) -> (usize, usize) {
    let own = nodes(value).map_or(0, |nodes| nodes.len());
    let targets = aliases(value).filter_map(|path| settled.get(path));
    targets.fold((0, own), |(depth, size), target| {
        let size = size.saturating_add(target.size.saturating_sub(1));
        (depth.max(target.depth + 1), size)
    })
}

/// `value` with each alias replaced by the value of the token it names, which is settled.
fn replace(value: &Json, settled: &BTreeMap<String, Settled>) -> Json {
    let mut out = value.clone();
    let mut stack = vec![&mut out];
    for _ in 0..Limit::ThemeTokens.max() {
        let Some(item) = stack.pop() else {
            break;
        };
        if let Some(target) = item.as_str().and_then(alias).and_then(|p| settled.get(p)) {
            *item = target.value.clone();
            continue;
        }
        match item {
            Json::Array(items) => stack.extend(items.iter_mut()),
            Json::Object(fields) => stack.extend(fields.values_mut()),
            _ => {}
        }
    }
    out
}

/// Every token of `tree` with its aliases replaced and its type settled: its own, else that of
/// the token its whole value names, else its nearest group's. A token that names a missing token
/// or a group, takes part in a cycle, sits at the end of a chain longer than
/// [`Limit::AliasChain`], or has no type, is reported and left out, as is a token whose alias
/// names one left out.
pub(crate) fn settle(tree: &TokenTree, at: &str, issues: &mut Issues) -> BTreeMap<String, Settled> {
    let mut settled = BTreeMap::new();
    let mut failed = BTreeSet::new();
    for start in tree.tokens.keys() {
        if settled.contains_key(start) || failed.contains(start) {
            continue;
        }
        let mut chain = vec![start.clone()];
        // Each step puts a token on the chain or takes one off for good, so the walk from one
        // token takes at most two steps for each token of the tree.
        for _ in 0..=2 * tree.tokens.len() {
            let Some(path) = chain.last().cloned() else {
                break;
            };
            match step(tree, &path, &chain, &settled, &failed) {
                Step::Settle(token) => {
                    settled.insert(path, token);
                    chain.pop();
                }
                Step::Follow(next) if chain.len() <= Limit::AliasChain.max() => chain.push(next),
                Step::Follow(_) => {
                    issues.push(too_deep(&place(at, &path)));
                    failed.extend(chain.drain(..));
                }
                Step::Fail(issue) => {
                    report(issues, at, issue);
                    failed.extend(chain.drain(..));
                }
            }
        }
        debug_assert!(chain.is_empty(), "the walk from `{start}` did not finish");
    }
    settled
}

/// The token at `at` sits at the end of a chain of aliases too long.
fn too_deep(at: &str) -> Issue {
    let problem = format!("its aliases go more than {} deep", Limit::AliasChain.max());
    Issue::new(
        at,
        problem,
        "refer to the token at the end of the chain directly",
    )
}

/// Records `issue`, found in the document `at`.
fn report(issues: &mut Issues, at: &str, issue: Option<Issue>) {
    if let Some(issue) = issue {
        issues.push(Issue {
            path: place(at, &issue.path),
            ..issue
        });
    }
}

enum Step {
    Settle(Settled),
    Follow(String),
    /// Leave out the chain, reporting the issue, if it is the cause.
    Fail(Option<Issue>),
}

/// The next step for the token at `path`, the last of `chain`.
fn step(
    tree: &TokenTree,
    path: &str,
    chain: &[String],
    settled: &BTreeMap<String, Settled>,
    failed: &BTreeSet<String>,
) -> Step {
    let fail = |problem: String, fix: &str| Step::Fail(Some(Issue::new(path, problem, fix)));
    let Some(Token { value, kind }) = tree.tokens.get(path) else {
        return Step::Fail(None);
    };
    if let Some(named) = aliases(value).find(|named| !settled.contains_key(*named)) {
        if failed.contains(named) {
            return Step::Fail(None);
        }
        if chain.iter().any(|link| link == named) {
            let fix = "break the loop: make one of its tokens a value, not an alias";
            return fail(format!("its alias `{{{named}}}` leads back to it"), fix);
        }
        if !tree.tokens.contains_key(named) {
            let what = if tree.groups.contains_key(named) {
                "a group"
            } else {
                "nothing"
            };
            let fix =
                "name a token, such as `{color.text}`, or a group's own token, `{group.$root}`";
            return fail(format!("`{{{named}}}` names {what}"), fix);
        }
        return Step::Follow(named.to_owned());
    }
    let whole = value
        .as_str()
        .and_then(alias)
        .and_then(|p| settled.get(p))
        .map(|s| s.kind);
    let Some(kind) = kind.or(whole).or_else(|| tree.group_type(path)) else {
        return fail(
            "it has no type".to_owned(),
            "give it a `$type`, or its group one",
        );
    };
    let (depth, size) = measure(value, settled);
    if depth > Limit::AliasChain.max() {
        return Step::Fail(Some(too_deep(path)));
    }
    if size > Limit::ThemeTokens.max() {
        let problem = format!(
            "with its aliases replaced, it holds more than {} values",
            Limit::ThemeTokens.max()
        );
        return fail(problem, "alias fewer or smaller tokens");
    }
    Step::Settle(Settled {
        kind,
        value: replace(value, settled),
        depth,
        size,
    })
}

#[cfg(test)]
mod tests;
