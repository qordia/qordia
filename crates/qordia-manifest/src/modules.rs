//! The modules a desk lists: where each comes from, the most it may have, and what the desk sets
//! for it. What each module is and asks for is in its own manifest, which the runtime loads.

use std::collections::BTreeMap;

use qordia_core::Limit;
use qordia_types::manifest_v1 as record;
use url::Url;

use crate::auth::roles_listed;
use crate::check::{SPLIT, key_path, within};
use crate::entry::{ModuleEntry, ModuleSource};
use crate::error::{Issue, Issues};
use crate::hotkey::Hotkey;
use crate::image::image;
use crate::integrity::Integrity;
use crate::location::{Base, is_loopback};
use crate::package::is_package_name;

const PIN_FIX: &str = "give the URL of the package's .tgz as `source`, and its `integrity`, as `npm view <package> dist.tarball dist.integrity` prints them";

/// The packages of Qordia's own modules, which a desk without a `modules` list gets, in order.
/// The launcher is first, so its command is the desk's home: the first in the tray menu.
pub const FIRST_PARTY: [&str; 5] = [
    "@qordia/launcher",
    "@qordia/intent-resolver",
    "@qordia/notification-center",
    "@qordia/dock",
    "@qordia/settings",
];

/// The package of Qordia's inspector, which a desk started with `--dev` gets after the modules
/// it lists.
pub const INSPECTOR: &str = "@qordia/inspector";

/// Whether the runtime ships the package `name` among its own modules: Qordia's own, and its
/// inspector. A desk needs nothing installed for these.
#[must_use]
pub fn ships_with_runtime(name: &str) -> bool {
    FIRST_PARTY.contains(&name) || name == INSPECTOR
}

/// The modules listed, in order, or Qordia's own when the manifest has no `modules` list. Their
/// roles are among the `granted`.
pub(crate) fn modules(
    records: Option<&record::Modules>,
    granted: Option<&record::Roles>,
    base: &Base,
    issues: &mut Issues,
) -> Vec<ModuleEntry> {
    let Some(records) = records else {
        return FIRST_PARTY.map(ModuleEntry::package).into();
    };
    if !within("modules", records.len(), Limit::Modules, SPLIT, issues) {
        return Vec::new();
    }
    let mut modules: Vec<ModuleEntry> = Vec::with_capacity(records.len());
    for (i, record) in records.iter().enumerate() {
        let Some(module) = module(("modules", i), record, granted, base, issues) else {
            continue;
        };
        if once(("modules", i), record, &module, &modules, issues) {
            modules.push(module);
        }
    }
    debug_assert!(modules.len() <= Limit::Modules.max());
    modules
}

/// The extensions listed, in order: each from a package or a folder on this computer, and none
/// that `modules` lists too, with no more of both than the desk may have. Their roles are among
/// the `granted`.
pub(crate) fn extensions(
    records: &[record::Module],
    modules: &[ModuleEntry],
    granted: Option<&record::Roles>,
    base: &Base,
    issues: &mut Issues,
) -> Vec<ModuleEntry> {
    if records.is_empty() {
        return Vec::new();
    }
    if base.url().scheme() != "file" {
        let fix = "list them in a desk on this computer, or leave `extensions` out";
        issues.push(Issue::new(
            "extensions",
            "a desk from a URL has no extensions",
            fix,
        ));
        return Vec::new();
    }
    // The desk's registry holds its modules and extensions together.
    let count = modules.len().saturating_add(records.len());
    if !within("extensions", count, Limit::Modules, SPLIT, issues) {
        return Vec::new();
    }
    let mut extensions: Vec<ModuleEntry> = Vec::with_capacity(records.len());
    for (i, record) in records.iter().enumerate() {
        if record.integrity.is_some() || Url::parse(&record.source).is_ok() {
            issues.push(Issue::new(
                format!("extensions[{i}].source"),
                "an extension comes from a package or folder beside the manifest, never from a URL or a .tgz",
                "use a package name such as `@acme/pricer`, installed with npm beside the manifest, or a path that starts with `./`",
            ));
            continue;
        }
        let Some(extension) = module(("extensions", i), record, granted, base, issues) else {
            continue;
        };
        let listed = modules.iter().chain(&extensions);
        if once(("extensions", i), record, &extension, listed, issues) {
            extensions.push(extension);
        }
    }
    extensions
}

/// Whether `entry`, read from `record` at `list[i]`, comes from a source that none of `listed`
/// does; reports it if not.
fn once<'a>(
    (list, i): (&str, usize),
    record: &record::Module,
    entry: &ModuleEntry,
    listed: impl IntoIterator<Item = &'a ModuleEntry>,
    issues: &mut Issues,
) -> bool {
    let fresh = !listed.into_iter().any(|m| m.source == entry.source);
    if !fresh {
        let problem = format!("`{}` is already listed", record.source);
        let fix = "list each module once, in `modules` or `extensions`";
        issues.push(Issue::new(format!("{list}[{i}].source"), problem, fix));
    }
    fresh
}

fn module(
    (list, i): (&str, usize),
    record: &record::Module,
    granted: Option<&record::Roles>,
    base: &Base,
    issues: &mut Issues,
) -> Option<ModuleEntry> {
    let at = |field: &str| format!("{list}[{i}].{field}");
    let limit = Limit::ContributionsPerModule;
    let fix = "set only what the module declares";
    let roles = roles_listed(record.roles.as_ref(), &at("roles"), granted, issues);
    within(&at("settings"), record.settings.len(), limit, fix, issues);
    within(&at("hotkeys"), record.hotkeys.len(), limit, fix, issues);
    within(&at("icons"), record.icons.len(), limit, fix, issues);
    let source = issues.keep(entry_source(
        &record.source,
        record.integrity.as_deref(),
        at,
        base,
    ))?;
    let permissions = record
        .permissions
        .as_ref()
        .map(|listed| listed.iter().copied().collect());
    if let ModuleSource::Remote(url) = &source
        && !is_loopback(url)
        && permissions.is_none()
    {
        issues.push(Issue::new(
            at("permissions"),
            format!("the module comes from `{url}`, whose manifest could change after it was listed"),
            "list what the module may have, such as `\"permissions\": [\"apps.launch\"]`, or `[]` for nothing",
        ));
    }
    Some(ModuleEntry {
        source,
        extension: list == "extensions",
        permissions,
        roles,
        settings: record.settings.clone(),
        hotkeys: hotkeys(&record.hotkeys, &at("hotkeys"), issues),
        icons: icons(&record.icons, &at("icons"), base, issues),
    })
}

/// The desk's icons for the module's dock items, by item id.
fn icons(
    raw: &BTreeMap<String, String>,
    path: &str,
    base: &Base,
    issues: &mut Issues,
) -> BTreeMap<String, Url> {
    let icons = raw.iter().filter_map(|(item, icon)| {
        let icon = image(icon, &key_path(path, item), base, issues)?;
        Some((item.clone(), icon))
    });
    icons.collect()
}

/// The desk's keys for the module's commands, by command id.
pub(crate) fn hotkeys(
    raw: &BTreeMap<String, String>,
    path: &str,
    issues: &mut Issues,
) -> BTreeMap<String, Hotkey> {
    let mut parsed = BTreeMap::new();
    for (command, key) in raw {
        let at = key_path(path, command);
        if let Some(hotkey) = issues.keep(Hotkey::parse(key, &at)) {
            parsed.insert(command.clone(), hotkey);
        }
    }
    parsed
}

/// Where the package listed as `raw` comes from: pinned by `integrity` if given, else as
/// [`source`] reads it. `at` gives the JSON path of a field of its entry.
pub(crate) fn entry_source(
    raw: &str,
    integrity: Option<&str>,
    at: impl Fn(&str) -> String,
    base: &Base,
) -> Result<ModuleSource, Issue> {
    match integrity {
        Some(integrity) => pinned(raw, integrity, at, base),
        None => source(raw, &at("source"), base),
    }
}

/// A package name as it is; a path or URL resolved against the manifest, as a folder.
fn source(raw: &str, path: &str, base: &Base) -> Result<ModuleSource, Issue> {
    if !is_path_or_url(raw) {
        if is_package_name(raw) {
            return Ok(ModuleSource::Package(raw.to_owned()));
        }
        return Err(Issue::new(
            path,
            format!("`{raw}` is not a package name, a relative path or a URL"),
            "use an npm package name such as `@qordia/dock`, a path that starts with `./`, or an https URL",
        ));
    }
    let mut url = base.resolve(raw, path)?;
    if url.path().to_ascii_lowercase().ends_with(".tgz") {
        let problem =
            format!("`{raw}` is a package's .tgz, which loads only pinned by its integrity");
        return Err(Issue::new(path, problem, PIN_FIX));
    }
    if !url.path().ends_with('/') {
        let folder = format!("{}/", url.path());
        url.set_path(&folder);
    }
    if url.scheme() == "file" {
        return Ok(ModuleSource::Folder(url));
    }
    Ok(ModuleSource::Remote(url))
}

/// A module pinned by `integrity` to the `.tgz` at `raw`, the path or URL of a file resolved
/// against the manifest, whatever its name ends in, as some registries' do not end in `.tgz`.
/// `at` gives the JSON path of a field of its entry.
fn pinned(
    raw: &str,
    integrity: &str,
    at: impl Fn(&str) -> String,
    base: &Base,
) -> Result<ModuleSource, Issue> {
    let integrity = parse_integrity(integrity, at("integrity"), PIN_FIX)?;
    let path = at("source");
    if is_path_or_url(raw) {
        let tarball = base.resolve(raw, &path)?;
        if !tarball.path().ends_with('/') {
            return Ok(ModuleSource::Pinned { tarball, integrity });
        }
    }
    let problem = format!("`{raw}` is not the path or URL of a file, its .tgz");
    Err(Issue::new(path, problem, PIN_FIX))
}

/// The integrity `raw` at `path`, or the problem with it and the `fix`.
pub(crate) fn parse_integrity(raw: &str, path: String, fix: &str) -> Result<Integrity, Issue> {
    Integrity::parse(raw).ok_or_else(|| {
        let problem = "it is not a sha512 hash in base64, such as npm writes";
        Issue::new(path, problem, fix)
    })
}

fn is_path_or_url(raw: &str) -> bool {
    let is_path = raw.starts_with("./") || raw.starts_with("../") || raw.starts_with('/');
    is_path || Url::parse(raw).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::location::testing::{base, local};

    #[test]
    fn sources_are_packages_folders_or_urls() {
        let package = |raw: &str| ModuleSource::Package(raw.to_owned());
        assert_eq!(
            source("@qordia/dock", "p", &local()),
            Ok(package("@qordia/dock"))
        );
        assert_eq!(source("audit-log", "p", &local()), Ok(package("audit-log")));
        let folder = Url::parse("file:///C:/desk/modules/audit/").unwrap();
        for raw in ["./modules/audit", "./modules/audit/"] {
            assert_eq!(
                source(raw, "p", &local()),
                Ok(ModuleSource::Folder(folder.clone()))
            );
        }
        let remote = Url::parse("https://modules.acme.example/audit/").unwrap();
        let at = "https://modules.acme.example/audit";
        assert_eq!(
            source(at, "p", &local()),
            Ok(ModuleSource::Remote(remote.clone()))
        );
        let desk = base("https://modules.acme.example/qordia.json");
        assert_eq!(
            source("./audit", "p", &desk),
            Ok(ModuleSource::Remote(remote))
        );
    }

    #[test]
    fn bad_sources_name_the_fix() {
        for raw in [
            "Dock",
            "@qordia",
            "@/dock",
            ".dock",
            "_dock",
            "a b",
            "modules\\audit",
        ] {
            let issue = source(raw, "modules[0].source", &local()).unwrap_err();
            assert_eq!(issue.path, "modules[0].source");
            assert!(
                issue
                    .problem
                    .ends_with("is not a package name, a relative path or a URL")
            );
        }
        let outside = source("../elsewhere", "p", &local()).unwrap_err();
        assert!(
            outside
                .problem
                .ends_with("is outside the manifest's folder"),
            "{outside}"
        );
        assert!(source("http://modules.acme.example/x", "p", &local()).is_err());
    }

    #[test]
    fn a_tgz_runs_only_pinned_by_its_integrity() {
        let integrity = format!("sha512-{}==", "A".repeat(86));
        let at = |field: &str| format!("modules[0].{field}");
        let desk = base("https://desks.acme.example/fx/qordia.json");
        let pin = |raw: &str, integrity: &str| pinned(raw, integrity, at, &desk);
        let tarball = "https://registry.acme.example/acme-audit/-/acme-audit-1.2.0.tgz";
        let Ok(ModuleSource::Pinned { tarball: url, .. }) = pin(tarball, &integrity) else {
            panic!("not pinned");
        };
        assert_eq!(url.as_str(), tarball);
        for raw in [
            "./modules/acme-audit-1.2.0.tgz",
            "https://npm.pkg.github.com/download/@acme/audit/1.2.0/0123abcd",
        ] {
            let pinned = pin(raw, &integrity);
            assert!(matches!(pinned, Ok(ModuleSource::Pinned { .. })), "{raw}");
        }

        for raw in [
            "@acme/audit",
            "./modules/audit/",
            "https://registry.acme.example/",
        ] {
            let issue = pin(raw, &integrity).unwrap_err();
            assert_eq!(issue.path, "modules[0].source", "{raw}");
            assert!(
                issue
                    .problem
                    .ends_with("is not the path or URL of a file, its .tgz"),
                "{issue}"
            );
        }
        let issue = pin(tarball, "sha512-A").unwrap_err();
        assert_eq!(issue.path, "modules[0].integrity");
        let issue = source(tarball, "modules[0].source", &desk).unwrap_err();
        assert!(
            issue
                .problem
                .ends_with("loads only pinned by its integrity"),
            "{issue}"
        );
    }
}
