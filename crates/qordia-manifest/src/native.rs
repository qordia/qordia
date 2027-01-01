//! Apps of `type` `native`: the program of each, how the desk runs it and how it gets a context. Nothing
//! here looks at the computer, so whether the program is there, and whether policy lets it start, comes
//! later.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_types::manifest_v1::{self as record, AppNative, NativeInstances};
use serde_json::{Map, Value};

use crate::arguments::{join_arguments, split_arguments};
use crate::check::{key_path, short_name, within};
use crate::error::{Issue, Issues};
use crate::intents::{CONTEXT_FIX, handled};
use crate::location::Base;
use crate::placeholders::{Template, Unfilled};
use crate::program::{NativePath, PATH_FIX, path_of};

/// The program of a native app, and how the desk runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Native {
    /// Where it is.
    pub path: NativePath,
    /// What it starts with.
    pub arguments: Vec<String>,
    /// Whether the desk runs one at a time: opening it again brings that one to the front.
    pub one: bool,
    /// Whether it ends with the desk.
    pub closes_with_desk: bool,
    /// How it gets a context.
    pub takes: Takes,
}

/// How a native app gets a context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Not at all.
    Nothing,
    /// As it speaks FDC3 over the desk's local bridge.
    Fdc3,
    /// As arguments that it starts with, for each type of context that it takes.
    Arguments(BTreeMap<String, Vec<Template>>),
}

impl Native {
    /// Whether the program joins the desk over its local bridge.
    #[must_use]
    pub const fn speaks_fdc3(&self) -> bool {
        matches!(self.takes, Takes::Fdc3)
    }

    /// The same program, with the arguments it has for `context` after its own. It takes no other.
    ///
    /// # Errors
    ///
    /// [`Unfilled`] when it takes no context of this type, or what is in `context` may not fill them.
    pub fn given(&self, context: &Map<String, Value>) -> Result<Self, Unfilled> {
        let mut arguments = self.arguments.clone();
        for template in self.templates(context)? {
            arguments.push(template.fill(context)?);
        }
        let count = Limit::NativeArguments.check(arguments.len());
        let length = join_arguments(&arguments).len();
        let length = Limit::NativeArgumentsBytes.check(length);
        count.and(length).map_err(|_| Unfilled::TooMuch)?;
        Ok(Self {
            path: self.path.clone(),
            arguments,
            takes: Takes::Nothing,
            ..*self
        })
    }

    /// Each argument that [`Self::given`] adds for `context`, after the entry of the manifest that
    /// makes it.
    ///
    /// # Errors
    ///
    /// As [`Self::given`].
    pub fn filled(&self, context: &Map<String, Value>) -> Result<Vec<(String, String)>, Unfilled> {
        let entries = self.templates(context)?.iter();
        let entries = entries.map(|template| template.entry.clone());
        // They come after its own.
        let given = self.given(context)?.arguments.into_iter();
        Ok(entries.zip(given.skip(self.arguments.len())).collect())
    }

    fn templates(&self, context: &Map<String, Value>) -> Result<&[Template], Unfilled> {
        let Takes::Arguments(by_type) = &self.takes else {
            return Err(Unfilled::Type);
        };
        let of_type = context.get("type").and_then(Value::as_str);
        let templates = of_type.and_then(|it| by_type.get(it));
        templates.map(Vec::as_slice).ok_or(Unfilled::Type)
    }
}

/// The program of `record`, an app of `type` `native`, once its `details` and its `native` are checked.
pub(crate) fn native(
    record: &record::App,
    base: &Base,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) -> Option<Native> {
    let line = record.details.arguments.as_deref().unwrap_or_default();
    let arguments = split_arguments(line).map_err(|error| {
        let fix = "give one line, with `\\\"` around an argument that has spaces";
        Issue::new(at("details.arguments"), error.to_string(), fix)
    });
    let arguments = issues.keep(arguments);
    let Some(path) = &record.details.path else {
        let problem = "a native app needs the `path` of its program";
        issues.push(Issue::new(at("details"), problem, PATH_FIX));
        return None;
    };
    let at_path = at("details.path");
    let fits = within(
        &at_path,
        path.len(),
        Limit::NativePathBytes,
        PATH_FIX,
        issues,
    );
    let path = fits.then(|| issues.keep(path_of(path, base, &at_path)))?;
    let none = AppNative::default();
    let runs = record.native.as_ref().unwrap_or(&none);
    let takes = takes(runs, at, issues);
    if let Some(takes) = takes.as_ref().filter(|it| **it != Takes::Fdc3) {
        check_interop(record, takes, at, issues);
    }
    Some(Native {
        path: path?,
        arguments: arguments?,
        one: runs.instances == Some(NativeInstances::One),
        closes_with_desk: runs.close_with_desk == Some(true),
        takes: takes?,
    })
}

/// How the app whose `native` is `runs` gets a context.
fn takes(runs: &AppNative, at: &impl Fn(&str) -> String, issues: &mut Issues) -> Option<Takes> {
    let path = at("native.contexts");
    if runs.fdc3 == Some(true) {
        if !runs.contexts.is_empty() {
            let problem = "a program that speaks FDC3 gets contexts over the bridge";
            let fix = "remove it, or `fdc3` if the program takes arguments";
            issues.push(Issue::new(path, problem, fix));
        }
        return Some(Takes::Fdc3);
    }
    if runs.contexts.is_empty() {
        return Some(Takes::Nothing);
    }
    let limit = Limit::NativeContexts;
    let fix = format!("list at most {} types of context", limit.max());
    if !within(&path, runs.contexts.len(), limit, &fix, issues) {
        return None;
    }
    let mut by_type = BTreeMap::new();
    for (of_type, entries) in &runs.contexts {
        let at = key_path(&path, of_type);
        short_name(of_type, &at, CONTEXT_FIX, issues);
        by_type.insert(of_type.clone(), templates(entries, &at, issues));
    }
    Some(Takes::Arguments(by_type))
}

/// The arguments that `entries`, found at `path`, are, without those it reports.
fn templates(entries: &[String], path: &str, issues: &mut Issues) -> Vec<Template> {
    let limit = Limit::NativeArguments;
    let fix = format!("give at most {} arguments", limit.max());
    if !within(path, entries.len(), limit, &fix, issues) {
        return Vec::new();
    }
    let read = entries.iter().enumerate().filter_map(|(i, entry)| {
        let template = Template::read(entry).map_err(|error| {
            let fix = "write a value of the context as `{id.ticker}`, and a brace as `{{` or `}}`";
            Issue::new(format!("{path}[{i}]"), error.to_string(), fix)
        });
        issues.keep(template)
    });
    read.collect()
}

/// Reports what `record`, a native app that speaks no FDC3 and gets contexts as `takes` says, lists of
/// that and cannot do.
fn check_interop(
    record: &record::App,
    takes: &Takes,
    at: &impl Fn(&str) -> String,
    issues: &mut Issues,
) {
    const SPEAKS: &str = "add `\"fdc3\": true` to its `native` if the program speaks FDC3";
    let intents = at("interop.intents.listensFor");
    for (intent, handler) in handled(record).into_iter().flatten() {
        let path = key_path(&intents, intent);
        let Takes::Arguments(by_type) = takes else {
            let problem = "the desk has no way to give this program an intent";
            let fix = format!("{SPEAKS}, or say in `native.contexts` how it gets a context");
            issues.push(Issue::new(path, problem, fix));
            continue;
        };
        if handler.contexts.is_empty() {
            let problem = "the program starts with a context, and this intent lists none";
            let fix =
                "list the types it takes, such as `fdc3.instrument`, or `fdc3.nothing` for none";
            issues.push(Issue::new(format!("{path}.contexts"), problem, fix));
        }
        for (j, of_type) in handler.contexts.iter().enumerate() {
            if !by_type.contains_key(of_type) {
                let problem = format!("`native.contexts` does not say how it gets a `{of_type}`");
                let fix = "add its arguments there, or remove it here";
                issues.push(Issue::new(format!("{path}.contexts[{j}]"), problem, fix));
            }
        }
        if handler.result_type.is_some() {
            let problem = "a program that does not speak FDC3 gives no result";
            issues.push(Issue::new(format!("{path}.resultType"), problem, SPEAKS));
        }
    }
    check_channels(record, at, issues);
}

/// Reports the channels that `record`, an app that does not speak FDC3, says it listens on.
fn check_channels(record: &record::App, at: &impl Fn(&str) -> String, issues: &mut Issues) {
    let Some(interop) = &record.interop else {
        return;
    };
    let user = interop.user_channels.iter();
    let user = user.map(|it| (at("interop.userChannels.listensFor"), &it.listens_for));
    let app = interop.app_channels.iter().enumerate();
    let app = app.map(|(i, it)| {
        let path = at(&format!("interop.appChannels[{i}].listensFor"));
        (path, &it.listens_for)
    });
    for (path, listens_for) in user.chain(app) {
        if !listens_for.is_empty() {
            let problem = "a program that does not speak FDC3 is on no channel";
            let fix = "remove it, or add `\"fdc3\": true` to its `native` if it does";
            issues.push(Issue::new(path, problem, fix));
        }
    }
}
