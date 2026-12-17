//! How [`crate::Registry::build`] merges what the desk's modules contribute: which modules it
//! runs, which key runs each command, and the order of dock items and interceptors.

use std::collections::BTreeSet;

use qordia_core::{AppId, Limit, without_directory};
use qordia_manifest::{ModuleEntry, Permission};
use qordia_types::module_manifest_v1::InterceptionPoint;
use semver::{Version, VersionReq};

use crate::chain::Stop;
use crate::contributions::{Command, DockItem};
use crate::id::{DESK_ID, ModuleId};
use crate::module::Module;
use crate::registry::{Contributed, Listed, Loaded, Problem};
use crate::settings::check_value;

pub(crate) fn accept(
    listed: Vec<Listed>,
    apps: &[AppId],
    runtime: &Version,
    problems: &mut Vec<Problem>,
) -> Vec<Loaded> {
    let mut modules: Vec<Loaded> = Vec::with_capacity(listed.len());
    for Listed { entry, module } in listed {
        if let Some(refusal) = refusal(&module, &entry, &modules, apps, runtime) {
            problems.push(refusal);
            continue;
        }
        let mut granted: BTreeSet<Permission> = match &entry.permissions {
            Some(ceiling) => module.permissions.intersection(ceiling).copied().collect(),
            None => module.permissions.clone(),
        };
        if !entry.roles.is_empty() && granted.remove(&Permission::AuthSignIn) {
            let problem = "it lists `roles`, and nobody has a role before they sign in, so it does not show `sign-in`";
            let fix =
                "remove its `roles` in the desk's manifest, or have another module fill `sign-in`";
            problems.push(Problem::new(&module.id, problem, fix));
        }
        desk_settings(&module, &entry, problems);
        modules.push(Loaded {
            module,
            entry,
            granted,
        });
    }
    modules
}

/// Whether `range` admits the runtime `version`. Ranges leave out pre-releases, so a pre-release
/// runtime is matched as its release.
#[must_use]
pub fn admits(range: &VersionReq, version: &Version) -> bool {
    range.matches(&Version::new(version.major, version.minor, version.patch))
}

/// Why a package whose `engine` is `range` does not run on the runtime `version`, if it does not.
#[must_use]
pub fn engine_problem(range: &VersionReq, version: &Version) -> Option<String> {
    let problem = || format!("it needs Qordia {range}, and this runtime is {version}");
    (!admits(range, version)).then(problem)
}

/// Why the desk cannot run `module`, listed as `entry`, if it cannot: it is in the wrong list, its
/// `engine` leaves out the runtime, or its id clashes with the desk's own, an accepted module's
/// or an app's.
fn refusal(
    module: &Module,
    entry: &ModuleEntry,
    accepted: &[Loaded],
    apps: &[AppId],
    runtime: &Version,
) -> Option<Problem> {
    let (id, from) = (&module.id, &entry.source);
    if module.process().is_some() != entry.extension {
        let (problem, fix) = if entry.extension {
            (
                "it is a web module, which the desk lists in `modules`",
                "move it to `modules`",
            )
        } else {
            (
                "it is an extension, which the desk lists in `extensions`",
                "move it to `extensions`",
            )
        };
        return Some(Problem::leaving_out(id, from, problem, fix));
    }
    if let Some(problem) = engine_problem(&module.engine, runtime) {
        return Some(Problem::leaving_out(
            id,
            from,
            problem,
            "use a version of the module made for this runtime",
        ));
    }
    if ModuleId::parse(DESK_ID).is_ok_and(|desk| id.clashes(&desk)) {
        let problem =
            format!("its id clashes with `{DESK_ID}`, which holds the desk's own settings");
        return Some(Problem::leaving_out(id, from, problem, "rename the module"));
    }
    if let Some(other) = accepted
        .iter()
        .map(|m| &m.module.id)
        .find(|other| id.clashes(other))
    {
        let problem = format!(
            "its id clashes with module `{other}`'s: they share a key, or one starts the other"
        );
        return Some(Problem::leaving_out(
            id,
            from,
            problem,
            "list only one of them, or rename one",
        ));
    }
    // FDC3 finds `chart@acme.example` as `chart` too, so a module named so would hide it.
    let named = |app: &&AppId| without_directory(app.as_str()) == id.as_str();
    if let Some(app) = apps.iter().find(named) {
        return Some(Problem::leaving_out(
            id,
            from,
            format!("the app `{app}` has the same id, or the same id before its `@`"),
            "rename the module or the app",
        ));
    }
    None
}

/// Reports each of the desk's values for the module's settings that the module does not
/// declare or allow. [`crate::Registry::setting`] leaves those out.
fn desk_settings(module: &Module, entry: &ModuleEntry, problems: &mut Vec<Problem>) {
    for (name, value) in &entry.settings {
        let checked = module.contributes.settings.get(name).map_or_else(
            || Err(format!("it has no setting `{name}`")),
            |setting| check_value(setting, value).map_err(|p| format!("setting `{name}`: {p}")),
        );
        if let Err(problem) = checked {
            let fix = "change or remove the value in the desk's `settings` for the module";
            problems.push(Problem::new(&module.id, problem, fix));
        }
    }
}

pub(crate) fn dock_items(
    modules: &[Loaded],
    commands: &[Contributed<Command>],
    problems: &mut Vec<Problem>,
) -> Vec<Contributed<DockItem>> {
    let mut items = Vec::new();
    for loaded in modules {
        let id = &loaded.module.id;
        for item in &loaded.module.contributes.dock_items {
            if commands.iter().any(|c| c.item.id == item.command) {
                items.push(Contributed {
                    module: id.clone(),
                    item: item.clone(),
                });
                continue;
            }
            let problem = format!(
                "dock item `{}` runs `{}`, which no module of the desk contributes",
                item.id, item.command
            );
            problems.push(Problem::new(
                id,
                problem,
                "list the module that contributes the command",
            ));
        }
    }
    // Stable, so equal orders keep the desk's order.
    items.sort_by_key(|c| c.item.order);
    items
}

/// The interceptors at `point` of the modules granted `broadcasts.intercept`: the first
/// [`Limit::InterceptorsPerChain`] in the desk's order, then by `order`.
pub(crate) fn interceptors(
    modules: &[Loaded],
    point: InterceptionPoint,
    problems: &mut Vec<Problem>,
) -> Vec<Stop> {
    let mut stops: Vec<(i64, Stop)> = Vec::new();
    let max = Limit::InterceptorsPerChain.max();
    for loaded in modules {
        let module = &loaded.module.id;
        let interceptors = loaded
            .module
            .contributes
            .interceptors
            .iter()
            .filter(|i| i.on == point);
        let mut interceptors = interceptors.peekable();
        if interceptors.peek().is_some()
            && !loaded.granted.contains(&Permission::BroadcastsIntercept)
        {
            let problem =
                "its interceptors do not run without the `broadcasts.intercept` permission";
            let fix = "ask for it in the module's manifest, and grant it in the desk's";
            problems.push(Problem::new(module, problem, fix));
            continue;
        }
        for interceptor in interceptors {
            let stop = Stop {
                module: module.clone(),
                interceptor: interceptor.id.clone(),
            };
            if stops.len() == max {
                let problem = format!(
                    "interceptor `{}` does not run: {max} others already see each message",
                    stop.interceptor
                );
                problems.push(Problem::new(
                    module,
                    problem,
                    "list fewer modules with interceptors",
                ));
                continue;
            }
            stops.push((interceptor.order.unwrap_or(0), stop));
        }
    }
    // Stable, so equal orders keep the desk's order.
    stops.sort_by_key(|(order, _)| *order);
    stops.into_iter().map(|(_, stop)| stop).collect()
}

/// Reports each module granted `permission` after another that a user may have with it, as only
/// their first uses it.
pub(crate) fn one_holder(modules: &[Loaded], permission: Permission, problems: &mut Vec<Problem>) {
    let holders = modules.iter().filter(|m| m.granted.contains(&permission));
    let holders: Vec<&Loaded> = holders.collect();
    for (at, later) in holders.iter().enumerate() {
        let mut before = holders.iter().take(at);
        let Some(first) = before.find(|first| meet(first, later)) else {
            continue;
        };
        let first = &first.module.id;
        let problem = format!(
            "`{first}` has `{permission}` too, and only the first module granted it uses it"
        );
        problems.push(Problem::new(
            &later.module.id,
            problem,
            format!("grant `{permission}` to one module only"),
        ));
    }
}

/// Whether one role, or none, is enough to have both modules.
fn meet(one: &Loaded, other: &Loaded) -> bool {
    let (one, other) = (&one.entry.roles, &other.entry.roles);
    one.is_empty() || other.is_empty() || !one.is_disjoint(other)
}
