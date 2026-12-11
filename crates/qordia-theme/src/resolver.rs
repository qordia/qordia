//! A theme's resolver document, of the design tokens Resolver 2025.10: sets of token sources,
//! modifiers that pick sources by an input, and the order to merge them in. A theme's one input
//! is the modifier `mode`, so the document resolves once for each of its contexts.

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues, key_path, within};
use serde_json::{Map, Value as Json};

use crate::look::Mode;
use crate::package::Reader;
use crate::source::ThemeFile;
use crate::tree::TokenTree;

/// The version of the Resolver format Qordia reads.
const VERSION: &str = "2025.10";
/// The modifier whose context is the mode shown.
const MODE: &str = "mode";

/// The tokens of each mode, merged in resolution order, their aliases not yet resolved.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Modes {
    pub(crate) light: TokenTree,
    pub(crate) dark: TokenTree,
    pub(crate) high_contrast: Option<TokenTree>,
}

/// One entry of `resolutionOrder`.
enum Step<'a> {
    Set(&'a Json),
    Modifier(&'a str, &'a Map<String, Json>),
}

/// Resolves `document`, read from `at`, for each context of `mode`.
pub(crate) fn modes(
    document: &Json,
    file: &ThemeFile,
    reader: &mut Reader<'_>,
    issues: &mut Issues,
) -> Option<Modes> {
    let at = file.as_str();
    let top = document
        .as_object()
        .filter(|d| d.get("version").and_then(Json::as_str) == Some(VERSION));
    let Some(top) = top else {
        let fix =
            format!("write a resolver document of version `{VERSION}` of the design tokens format");
        issues.push(Issue::new(at, "it is not a resolver document", fix));
        return None;
    };
    for key in top.keys().filter(|k| {
        !matches!(
            k.as_str(),
            "version"
                | "name"
                | "description"
                | "sets"
                | "modifiers"
                | "resolutionOrder"
                | "$schema"
                | "$extensions"
        )
    }) {
        issues.push(Issue::new(
            key_path(at, key),
            "the resolver format has no such field",
            "remove it",
        ));
    }
    let order = order(top, at, issues)?;
    let (mode, contexts) = mode_contexts(&order, at, issues)?;
    let mut resolve = |context: &str| merge(top, &order, mode, context, file, reader, issues);
    let light = resolve(Mode::Light.name())?;
    let dark = resolve(Mode::Dark.name())?;
    let high = Mode::HighContrast.name();
    let high_contrast = if has(&contexts, high) {
        Some(resolve(high)?)
    } else {
        None
    };
    Some(Modes {
        light,
        dark,
        high_contrast,
    })
}

/// The entries of `resolutionOrder`, each a set or a modifier, at most
/// [`Limit::ResolverEntries`].
fn order<'a>(top: &'a Map<String, Json>, at: &str, issues: &mut Issues) -> Option<Vec<Step<'a>>> {
    let fix = "list the sets and modifiers to merge, in order";
    let Some(listed) = top.get("resolutionOrder").and_then(Json::as_array) else {
        issues.push(Issue::new(
            format!("{at}#resolutionOrder"),
            "it is missing",
            fix,
        ));
        return None;
    };
    if !within(
        &format!("{at}#resolutionOrder"),
        listed.len(),
        Limit::ResolverEntries,
        fix,
        issues,
    ) {
        return None;
    }
    let mut steps = Vec::with_capacity(listed.len());
    for (n, entry) in listed.iter().enumerate() {
        let here = format!("{at}#resolutionOrder[{n}]");
        let reference = entry.get("$ref").and_then(Json::as_str);
        let step = match (reference, entry.get("type").and_then(Json::as_str)) {
            (Some(reference), _) => named(top, reference),
            (None, Some("set")) => Some(Step::Set(entry)),
            (None, Some("modifier")) => entry
                .as_object()
                .map(|m| Step::Modifier(entry_name(entry), m)),
            _ => None,
        };
        let Some(step) = step else {
            let fix = "refer to `#/sets/<name>` or `#/modifiers/<name>`, or write a set or modifier with its `type` and `name`";
            issues.push(Issue::new(here, "it is not a set or modifier", fix));
            return None;
        };
        steps.push(step);
    }
    Some(steps)
}

fn entry_name(entry: &Json) -> &str {
    entry.get("name").and_then(Json::as_str).unwrap_or("")
}

/// The set or modifier `reference` names in this document.
fn named<'a>(top: &'a Map<String, Json>, reference: &str) -> Option<Step<'a>> {
    if let Some(name) = reference.strip_prefix("#/sets/") {
        return top.get("sets").and_then(|s| s.get(name)).map(Step::Set);
    }
    let name = reference.strip_prefix("#/modifiers/")?;
    let modifier = top.get("modifiers")?.as_object()?.get_key_value(name)?;
    modifier
        .1
        .as_object()
        .map(|m| Step::Modifier(modifier.0.as_str(), m))
}

/// The `mode` modifier's name as written and its contexts, which include `light` and `dark`.
/// Every other modifier needs a `default`, as the theme gives no other input.
fn mode_contexts<'a>(
    order: &[Step<'a>],
    at: &str,
    issues: &mut Issues,
) -> Option<(&'a str, Vec<&'a str>)> {
    let mut mode = None;
    for step in order {
        let Step::Modifier(name, modifier) = step else {
            continue;
        };
        let contexts: Vec<&str> = modifier
            .get("contexts")
            .and_then(Json::as_object)
            .map(|c| c.keys().map(String::as_str).collect())
            .unwrap_or_default();
        let default = modifier.get("default").and_then(Json::as_str);
        let here = format!("{at}#modifiers.{name}");
        if default.is_some_and(|d| !contexts.contains(&d)) {
            issues.push(Issue::new(
                format!("{here}.default"),
                "it is not one of the modifier's contexts",
                "name one of its contexts",
            ));
        }
        if name.eq_ignore_ascii_case(MODE) {
            mode = Some((*name, contexts));
        } else if default.is_none() {
            let fix = format!("give it a `default`: a theme's only input is `{MODE}`");
            issues.push(Issue::new(here, "it has no default", fix));
        }
    }
    let both = |contexts: &[&str]| {
        [Mode::Light, Mode::Dark]
            .iter()
            .all(|m| has(contexts, m.name()))
    };
    match mode {
        Some((name, contexts)) if both(&contexts) => Some((name, contexts)),
        _ => {
            let fix = format!(
                "add a modifier `{MODE}` with the contexts `light` and `dark`, and `high-contrast` if you like, to `resolutionOrder`"
            );
            issues.push(Issue::new(at, "it has no mode with light and dark", fix));
            None
        }
    }
}

/// Whether `contexts` has `name`, in any case.
fn has(contexts: &[&str], name: &str) -> bool {
    contexts.iter().any(|c| c.eq_ignore_ascii_case(name))
}

/// The tokens for `context` of `mode`: the sources of each step, merged in order.
fn merge(
    top: &Map<String, Json>,
    order: &[Step<'_>],
    mode: &str,
    context: &str,
    file: &ThemeFile,
    reader: &mut Reader<'_>,
    issues: &mut Issues,
) -> Option<TokenTree> {
    let at = file.as_str();
    let mut tree = TokenTree::default();
    for step in order {
        let sources = match step {
            Step::Set(set) => set.get("sources"),
            Step::Modifier(name, modifier) => {
                let pick = if *name == mode {
                    Some(context)
                } else {
                    modifier.get("default").and_then(Json::as_str)
                };
                let contexts = modifier.get("contexts").and_then(Json::as_object);
                contexts
                    .and_then(|c| {
                        c.iter()
                            .find(|(k, _)| pick.is_some_and(|p| k.eq_ignore_ascii_case(p)))
                    })
                    .map(|(_, v)| v)
            }
        };
        let Some(sources) = sources.and_then(Json::as_array) else {
            issues.push(Issue::new(
                at,
                "a set or context has no list of sources",
                "give each a `sources` list of token documents or `$ref`s",
            ));
            return None;
        };
        for source in expand(top, sources, at, issues)? {
            tree.merge(&reader.source(source, file, issues)?);
            tree.within(at, issues).then_some(())?;
        }
    }
    Some(tree)
}

/// `sources` with each `#/sets/<name>` replaced by that set's sources, at most
/// [`Limit::ResolverEntries`] of them.
fn expand<'a>(
    top: &'a Map<String, Json>,
    sources: &'a [Json],
    at: &str,
    issues: &mut Issues,
) -> Option<Vec<&'a Json>> {
    let mut out = Vec::new();
    let mut stack: Vec<&Json> = sources.iter().rev().collect();
    for _ in 0..=Limit::ResolverEntries.max() {
        let Some(source) = stack.pop() else {
            return Some(out);
        };
        let reference = source.get("$ref").and_then(Json::as_str);
        match reference.and_then(|r| r.strip_prefix("#/sets/")) {
            Some(name) => {
                let inner = top
                    .get("sets")
                    .and_then(|s| s.get(name))
                    .and_then(|s| s.get("sources"))
                    .and_then(Json::as_array);
                let Some(inner) = inner else {
                    issues.push(Issue::new(
                        at,
                        format!("`#/sets/{name}` names no set"),
                        "name a set of `sets`",
                    ));
                    return None;
                };
                stack.extend(inner.iter().rev());
            }
            None => out.push(source),
        }
    }
    let fix = "use fewer sets, and do not let a set include itself";
    within(
        at,
        Limit::ResolverEntries.max() + 1,
        Limit::ResolverEntries,
        fix,
        issues,
    );
    None
}
