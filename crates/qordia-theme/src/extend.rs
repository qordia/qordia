//! Groups that extend another (`$extends`): each takes the tokens and groups of the group it
//! names that it does not have itself. They apply once every layer is merged, so a later layer's
//! token reaches every group that extends its group, as it reaches every alias of it.

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues};

use crate::tree::{TokenTree, below, place};

/// Applies every `$extends` of `tree`: a group's own wins over what it extends, and what a group
/// inside it extends wins over what the group extends. A group takes what it extends once every
/// `$extends` that changes that has applied. A group that names no group, a group around it or
/// inside it, or extends in a loop, is reported.
pub(crate) fn extend(tree: &mut TokenTree, at: &str, issues: &mut Issues) {
    let mut pending: Vec<(String, String)> = tree
        .groups
        .iter()
        .filter_map(|(path, group)| group.extends.clone().map(|target| (path.clone(), target)))
        .collect();
    pending.retain(|(group, target)| {
        let problem = if inside(group, target) || inside(target, group) {
            "a group around it or inside it"
        } else if tree.tokens.contains_key(target) {
            "a token"
        } else if tree.groups.contains_key(target) {
            return true;
        } else {
            "nothing"
        };
        let fix = "name another group, such as `{button.base}`";
        let at = place(at, &format!("{group}.$extends"));
        issues.push(Issue::new(
            at,
            format!("`{{{target}}}` names {problem}"),
            fix,
        ));
        false
    });
    let (order, waiting) = order(&pending);
    for (group, target) in order.iter().filter_map(|index| pending.get(*index)) {
        copy(tree, target, group);
        if !tree.within(at, issues) {
            return;
        }
    }
    let left = pending
        .iter()
        .zip(waiting)
        .filter(|(_, count)| count.is_some());
    for ((group, target), _) in left {
        let fix = "break the loop: let one of its groups stop extending";
        let at = place(at, &format!("{group}.$extends"));
        issues.push(Issue::new(
            at,
            format!("extending `{{{target}}}` leads back to it"),
            fix,
        ));
    }
}

/// Whether `path` is `around` or inside it.
fn inside(path: &str, around: &str) -> bool {
    around.is_empty()
        || path
            .strip_prefix(around)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// The order to apply `pending` in, each after every one it waits for, and how many each left
/// out still waits for: those wait in a loop. Each is counted once, so this takes time in the
/// square of their number however their names sort.
fn order(pending: &[(String, String)]) -> (Vec<usize>, Vec<Option<usize>>) {
    let mut waiting: Vec<Option<usize>> = pending
        .iter()
        .map(|item| Some(pending.iter().filter(|other| waits(item, other)).count()))
        .collect();
    let mut ready: Vec<usize> = (0..pending.len())
        .filter(|index| waiting.get(*index) == Some(&Some(0)))
        .collect();
    let mut order = Vec::with_capacity(pending.len());
    for _ in 0..pending.len() {
        let Some((index, done)) = ready.pop().and_then(|i| Some((i, pending.get(i)?))) else {
            break;
        };
        order.push(index);
        if let Some(count) = waiting.get_mut(index) {
            *count = None;
        }
        let counts = pending.iter().zip(&mut waiting).enumerate();
        for (next, (_, count)) in counts.filter(|(_, (item, _))| waits(item, done)) {
            *count = count.map(|c| c.saturating_sub(1));
            if *count == Some(0) {
                ready.push(next);
            }
        }
    }
    (order, waiting)
}

/// Whether `item`'s `$extends` applies after `other`'s: `other` changes what `item` takes, as
/// its group is in `item`'s target or around it, or its group is inside `item`'s, and inner
/// groups go first. A group around both goes after `item` instead.
fn waits((group, target): &(String, String), (other, _): &(String, String)) -> bool {
    other != group
        && (inside(other, target)
            || inside(other, group)
            || (inside(target, other) && !inside(group, other)))
}

/// Copies into `group` what `target` has that `group` does not.
fn copy(tree: &mut TokenTree, target: &str, group: &str) {
    let moved = |path: &str| format!("{group}{}", path.get(target.len()..).unwrap_or(""));
    let tokens: Vec<(String, _)> = tree
        .tokens
        .range(below(target))
        .map(|(path, token)| (moved(path), token.clone()))
        .filter(|(path, _)| !tree.groups.contains_key(path) && !token_above(tree, path, group))
        .collect();
    let groups: Vec<(String, _)> = tree
        .groups
        .range(below(target))
        .map(|(path, inner)| (moved(path), inner.kind))
        .filter(|(path, _)| !token_above(tree, path, group))
        .collect();
    let kind = tree.groups.get(target).and_then(|g| g.kind);
    for (path, kind) in groups.into_iter().chain([(group.to_owned(), kind)]) {
        let mine = tree.groups.entry(path).or_default();
        mine.kind = mine.kind.or(kind);
    }
    tree.tokens.extend(tokens);
}

/// Whether `group` has a token at `path`, or above it.
fn token_above(tree: &TokenTree, path: &str, group: &str) -> bool {
    let mut above = path;
    for _ in 0..=Limit::TokenDepth.max() {
        if tree.tokens.contains_key(above) {
            return true;
        }
        match above.rsplit_once('.') {
            Some((parent, _)) if parent.len() > group.len() => above = parent,
            _ => break,
        }
    }
    false
}

#[cfg(test)]
mod tests;
