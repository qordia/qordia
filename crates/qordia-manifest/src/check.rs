//! Stage 2: the generated record to the checked [`Manifest`]. Every check runs, so one pass
//! reports every issue (up to `Limit::ManifestIssues`), each with its JSON path and a fix.

use std::collections::BTreeSet;

use qordia_core::{AppId, Limit, is_given_name, is_lowercase_name};
use qordia_types::manifest_v1 as record;
use qordia_workspace::PlatformId;

use crate::error::{Issue, Issues, ManifestError};
use crate::location::Base;
use crate::model::{Manifest, Platform, Source, Workspace, WorkspaceId};
use crate::{agents, apps, auth, categories, endpoints, modules, state, strings, team, theme};
use qordia_windows::{Protection, Snapping};

pub(crate) const SPLIT: &str = "split the desk into several manifests";

/// Checks `manifest`, which was parsed from `source`, loaded from `base`.
pub(crate) fn check(
    manifest: &record::PlatformManifest,
    base: &Base,
    source: &[u8],
) -> Result<Manifest, ManifestError> {
    let mut issues = Issues::default();
    let platform = platform(&manifest.platform, base, &mut issues);
    let scopes = auth::desk_scopes(manifest.auth.as_ref(), &mut issues);
    let auth = manifest.auth.as_ref();
    let granted = auth.and_then(|auth| auth.roles.as_ref());
    let apps = apps::apps(&manifest.apps, &scopes, granted, base, &mut issues);
    let categories = categories::check(&manifest.categories, base, &mut issues);
    agents::check(manifest, &mut issues);
    let state = state::check(manifest, &scopes, &mut issues);
    let endpoints = endpoints::check(manifest, &scopes, &state, &mut issues);
    let auth = auth.and_then(|record| auth::check(record, scopes, &mut issues));
    // Only web apps have windows to open.
    let web = manifest
        .apps
        .iter()
        .filter(|a| a.type_ == record::AppType::Web);
    let known: BTreeSet<&str> = web.map(|a| a.app_id.as_str()).collect();
    let workspaces = workspaces(&manifest.workspaces, &known, &mut issues);
    // When the list itself was rejected, the start workspace cannot be checked against it.
    let start = manifest.platform.start_workspace.as_deref();
    let start_workspace = workspaces
        .as_deref()
        .zip(start)
        .and_then(|(listed, id)| start_workspace(id, listed, &mut issues));
    let workspaces = workspaces.unwrap_or_default();
    let modules = modules::modules(manifest.modules.as_ref(), granted, base, &mut issues);
    let listed = &manifest.extensions;
    let extensions = modules::extensions(listed, &modules, granted, base, &mut issues);
    let theme = theme::theme(manifest.theme.as_ref(), base, &mut issues);
    let windows = windows(manifest.windows.as_ref(), &mut issues);
    let team = team::team(manifest.team.as_ref(), granted, base, &mut issues);
    let strings = strings::strings(&manifest.strings, base, &mut issues);
    let desk_id = desk_id(base, &manifest.platform.id, &mut issues);
    let runtime_version = runtime_version(manifest.runtime.as_ref(), &mut issues);
    issues.finish(platform.map(|platform| Manifest {
        location: base.url().clone(),
        source: Source(source.to_vec()),
        desk_id,
        platform,
        apps,
        categories,
        endpoints,
        workspaces,
        start_workspace,
        auth,
        state,
        modules,
        extensions,
        theme,
        windows,
        team,
        strings,
        protection: Protection::default(),
        runtime_version,
    }))
}

/// How windows behave, as `record` has it.
fn windows(record: Option<&record::DeskWindows>, issues: &mut Issues) -> record::DeskWindows {
    let windows = record.cloned().unwrap_or_default();
    let distance = windows.snap_distance;
    if let Some(distance) = distance.filter(|it| !Snapping::DISTANCES.contains(it)) {
        let (least, most) = Snapping::DISTANCES.into_inner();
        let problem = format!("{distance} pixels is out of range");
        let fix = format!("use {least} to {most}");
        issues.push(Issue::new("windows.snapDistance", problem, fix));
    }
    windows
}

/// The runtime's version the desk is made for, if it names one, exactly.
fn runtime_version(
    runtime: Option<&record::DeskRuntime>,
    issues: &mut Issues,
) -> Option<semver::Version> {
    let version = &runtime?.version;
    if let Ok(exact) = semver::Version::parse(version) {
        return Some(exact);
    }
    let problem = format!("`{version}` is not one version, exactly");
    let fix = "give the runtime's version as `qordia --version` prints it, such as `0.4.2`";
    issues.push(Issue::new("runtime.version", problem, fix));
    None
}

/// Whether `count` is within `limit`; reports an issue at `path` when it is not.
pub fn within(path: &str, count: usize, limit: Limit, fix: &str, issues: &mut Issues) -> bool {
    let checked = limit
        .check(count)
        .map_err(|error| Issue::new(path, error.to_string(), fix));
    issues.keep(checked).is_some()
}

/// Whether `text` has more than white space; reports an issue at `path` when it does not.
pub fn not_blank(text: &str, path: String, fix: &str, issues: &mut Issues) -> bool {
    let blank = text.trim().is_empty();
    if blank {
        issues.push(Issue::new(path, "it is empty", fix));
    }
    !blank
}

/// The JSON path of the entry `key` of the map at `path`, with the key quoted and escaped as a
/// JSON string, such as `apps[0].hotkeys["save"]`.
#[must_use]
pub fn key_path(path: &str, key: &str) -> String {
    format!("{path}[{}]", serde_json::Value::from(key))
}

/// Reports an issue at `path` when `name`, such as an FDC3 intent name or context type, or a value
/// a provider sends, is not one that could be sent: blank, padded with spaces, or longer than
/// `Limit::IdLength` bytes.
pub fn short_name(name: &str, path: &str, fix: &str, issues: &mut Issues) {
    if !not_blank(name, path.to_owned(), fix, issues) {
        return;
    }
    if name.trim() != name {
        let problem = format!("`{name}` has spaces at either end");
        issues.push(Issue::new(path, problem, fix));
        return;
    }
    let fix = format!("shorten it to {} bytes or fewer", Limit::IdLength.max());
    within(path, name.len(), Limit::IdLength, &fix, issues);
}

/// The desk id names the desk's data folder and lock, so its length is capped as a whole.
fn desk_id(base: &Base, platform_id: &str, issues: &mut Issues) -> String {
    let desk_id = base.desk_id(platform_id);
    if let Err(error) = Limit::DeskIdLength.check(desk_id.len()) {
        issues.push(Issue::new(
            "platform.id",
            format!("the desk id `{desk_id}` is too long: {error}"),
            "use a shorter `platform.id`, or serve the manifest from a shorter host name",
        ));
    }
    desk_id
}

/// Whether `text` may name a setting, or be the id of a module or of something it adds: ASCII
/// letters, digits, `.`, `_` and `-`, starting with a letter or digit, within `limit`.
#[must_use]
pub fn is_identifier(text: &str, limit: Limit) -> bool {
    let first = text.bytes().next();
    first.is_some_and(|b| b.is_ascii_alphanumeric()) && is_plain(text, b"._-", limit)
}

/// Whether `text` is ASCII letters, digits and `marks`, at least one, within `limit`.
#[must_use]
pub(crate) fn is_plain(text: &str, marks: &[u8], limit: Limit) -> bool {
    let allowed = |b: u8| b.is_ascii_alphanumeric() || marks.contains(&b);
    !text.is_empty() && limit.check(text.len()).is_ok() && text.bytes().all(allowed)
}

/// Reports the `name` the desk gives something of a `kind`, such as `a role`, at `path`, with an
/// example of one, unless it is lowercase letters, digits and hyphens, within [`Limit::GivenNameLength`].
pub(crate) fn given_name(
    name: &str,
    path: &str,
    (kind, example): (&str, &str),
    issues: &mut Issues,
) {
    if !is_given_name(name) {
        let problem = format!("`{name}` is not {kind}'s name");
        let max = Limit::GivenNameLength.max();
        let fix =
            format!("use at most {max} lowercase letters, digits and hyphens, such as `{example}`");
        issues.push(Issue::new(path, problem, fix));
    }
}

/// Whether `id` is the id of a module, a theme or a string package, such as `acme.brand`:
/// lowercase letters and digits with `.` and `-` inside, within [`Limit::ModuleIdLength`].
#[must_use]
pub fn is_module_id(id: &str) -> bool {
    is_lowercase_name(id, b".-") && Limit::ModuleIdLength.check(id.len()).is_ok()
}

/// Whether `raw` may be a desk's `platform.id`: lowercase letters, digits and hyphens, starting
/// and ending with a letter or digit, which is safe as a segment of the runtime's app identifier,
/// and as long as a desk's id may be.
#[must_use]
pub fn is_platform_id(raw: &str) -> bool {
    is_lowercase_name(raw, b"-") && PlatformId::parse(raw).is_ok()
}

/// Whether `raw` is one version, exactly, as a desk's `runtime.version` names it.
#[must_use]
pub fn is_exact_version(raw: &str) -> bool {
    semver::Version::parse(raw).is_ok()
}

/// The desk's `platform.id`, `raw`.
pub(crate) fn platform_id(raw: &str, issues: &mut Issues) -> Option<PlatformId> {
    let id = PlatformId::parse(raw).ok().filter(|_| is_platform_id(raw));
    if id.is_none() {
        issues.push(Issue::new(
            "platform.id",
            format!("`{raw}` is not a valid desk id"),
            "use lowercase letters, digits and hyphens, starting and ending with a letter or digit, such as `acme-trading`",
        ));
    }
    id
}

fn platform(record: &record::Platform, base: &Base, issues: &mut Issues) -> Option<Platform> {
    let id = platform_id(&record.id, issues);
    let fix = "give the desk a display name, such as `Acme Trading`";
    not_blank(&record.name, "platform.name".to_owned(), fix, issues);
    let icon = record
        .icon
        .as_deref()
        .and_then(|raw| issues.keep(base.resolve(raw, "platform.icon")));
    Some(Platform {
        id: id?,
        name: record.name.clone(),
        icon,
    })
}

/// The workspaces that pass every check, or `None` when there are too many to check.
fn workspaces(
    records: &[record::Workspace],
    known: &BTreeSet<&str>,
    issues: &mut Issues,
) -> Option<Vec<Workspace>> {
    let count = records.len();
    if !within("workspaces", count, Limit::Workspaces, SPLIT, issues) {
        return None;
    }
    let mut workspaces: Vec<Workspace> = Vec::with_capacity(count);
    for (i, record) in records.iter().enumerate() {
        let Some(workspace) = workspace(i, record, known, issues) else {
            continue;
        };
        if workspaces.iter().any(|w| w.id == workspace.id) {
            let problem = format!("`{}` is already the id of another workspace", workspace.id);
            let fix = "give every workspace a unique id";
            issues.push(Issue::new(format!("workspaces[{i}].id"), problem, fix));
            continue;
        }
        workspaces.push(workspace);
    }
    Some(workspaces)
}

fn workspace(
    i: usize,
    record: &record::Workspace,
    known: &BTreeSet<&str>,
    issues: &mut Issues,
) -> Option<Workspace> {
    let at = |field: &str| format!("workspaces[{i}].{field}");
    let id = WorkspaceId::parse(&record.id).map_err(|e| {
        let fix = "use visible ASCII characters only, with no spaces, such as `trading`";
        Issue::new(at("id"), e.to_string(), fix)
    });
    let id = issues.keep(id);
    not_blank(
        &record.title,
        at("title"),
        "give the workspace a display title",
        issues,
    );
    let fix = "open fewer apps in one workspace";
    if !within(&at("apps"), record.apps.len(), Limit::Windows, fix, issues) {
        return None;
    }
    let mut apps = Vec::with_capacity(record.apps.len());
    for (j, entry) in record.apps.iter().enumerate() {
        if !known.contains(entry.app_id.as_str()) {
            let problem = format!("`{}` is not the appId of a web app in `apps`", entry.app_id);
            let fix = "use the appId of a web app in this manifest: an app of `type` `other` has no window";
            issues.push(Issue::new(at(&format!("apps[{j}].appId")), problem, fix));
        }
        // An app id that fails to parse is reported once, at the app itself.
        apps.extend(AppId::parse(&entry.app_id).ok());
    }
    Some(Workspace {
        id: id?,
        title: record.title.clone(),
        apps,
    })
}

fn start_workspace(
    raw: &str,
    workspaces: &[Workspace],
    issues: &mut Issues,
) -> Option<WorkspaceId> {
    let found = workspaces.iter().find(|w| w.id.as_str() == raw);
    if found.is_none() {
        issues.push(Issue::new(
            "platform.startWorkspace",
            format!("`{raw}` is not the id of any workspace in `workspaces`"),
            "use the id of a workspace in this manifest, or remove `startWorkspace`",
        ));
    }
    found.map(|w| w.id.clone())
}
