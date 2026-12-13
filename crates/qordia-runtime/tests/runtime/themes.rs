//! The theme a desk loads as it starts: from a folder or a pinned `.tgz`, refused when it holds
//! code, does not resolve, or comes from where policy does not allow, and recorded either way.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use qordia_audit::fakes::RecordedAudit;
use qordia_core::ErrorCode;
use qordia_manifest::Integrity;
use qordia_policy::Policies;
use qordia_runtime::{forget_unpinned, load_theme};
use qordia_strings::Catalogs;
use qordia_theme::fakes::default_with;
use qordia_theme::{Listed, ThemeFile, ThemeSource, ThemeStack};
use qordia_types::audit_event_v1::AuditType;
use serde_json::{Value, json};

use crate::loading::{VERSION, desk_in, machine_policy, unmanaged};
use crate::pinning::{PackageLoad, cache, kept, served_from};
use crate::support::{CannedFetch, no_fetch, now};
use qordia_modules::fakes::packed;

const TARBALL: &str = "https://themes.acme.example/brand/-/brand-1.2.0.tgz";

/// Qordia's default theme with `id` as its id, and `extra` files, by path.
fn theme_files(id: &str, extra: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
    let files = default_with(|manifest| manifest["id"] = json!(id));
    let mut written = Vec::new();
    for Listed { path, .. } in files.list(64).unwrap() {
        let bytes = files.read(&ThemeFile::parse(&path).unwrap(), usize::MAX);
        written.push((path, bytes.unwrap()));
    }
    let extra = extra
        .iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()));
    written.extend(extra);
    written
}

/// Writes the theme of [`theme_files`] into `folder`.
fn write_theme(folder: &Path, id: &str, extra: &[(&str, &str)]) {
    for (path, bytes) in theme_files(id, extra) {
        let at = folder.join(path);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(at, bytes).unwrap();
    }
}

/// Changes the manifest of the theme in `folder` with `change`.
fn edit_manifest(folder: &Path, change: impl FnOnce(&mut Value)) {
    let at = folder.join("qordia-theme.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&at).unwrap()).unwrap();
    change(&mut manifest);
    fs::write(at, manifest.to_string()).unwrap();
}

/// The desk's theme with its strings, or why it is refused.
type Loaded = Result<Option<(ThemeStack, Catalogs)>, String>;

/// What the desk in `root/desk` that gives `theme` loads through `fetch` under `policies`, and
/// what its auditor recorded.
fn load(
    root: &Path,
    theme: &Value,
    fetch: &CannedFetch,
    policies: &Policies,
) -> (Loaded, Arc<RecordedAudit>) {
    let (manifest, version) = (desk_in(root, "theme", theme), VERSION);
    let with = PackageLoad::new(root);
    let (folders, oversight) = (with.folders(), with.oversight(policies));
    let loading = load_theme(
        &manifest,
        &version,
        fetch,
        folders,
        oversight,
        &with.secrets,
    );
    (now(loading), with.sink)
}

#[test]
fn a_desk_that_names_no_theme_loads_none() {
    let root = tempfile::tempdir().unwrap();
    let (loaded, sink) = load(root.path(), &json!({}), &no_fetch(), &unmanaged());
    assert!(loaded.unwrap().is_none());
    assert_eq!(sink.types(), []);
}

#[test]
fn a_theme_in_a_folder_loads_with_the_desks_tokens_and_is_recorded() {
    let root = tempfile::tempdir().unwrap();
    let tray = ("assets/tray.png", "png");
    write_theme(&root.path().join("desk/themes/acme"), "acme.brand", &[tray]);
    let theme = json!({"source": "./themes/acme",
        "overrides": {"color": {"accent": {"$value": {"colorSpace": "srgb", "components": [0.04, 0.36, 0.68]}}}}});
    let (loaded, sink) = load(root.path(), &theme, &no_fetch(), &unmanaged());
    let (loaded, _) = loaded.unwrap().unwrap();
    assert_eq!(loaded.package().about().id(), "acme.brand");
    let asset = loaded
        .files()
        .unwrap()
        .asset(&ThemeFile::parse(tray.0).unwrap());
    assert_eq!(
        asset.unwrap(),
        b"png",
        "its assets are read from its folder"
    );
    assert_eq!(sink.types(), [AuditType::ThemeLoaded]);
    let recorded = sink.records()[0].theme.clone().unwrap();
    assert_eq!(recorded.id.as_deref(), Some("acme.brand"));
    assert!(recorded.from.unwrap().ends_with("/desk/themes/acme/"));
}

#[test]
fn a_theme_that_holds_code_does_not_resolve_or_needs_another_runtime_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("desk/themes/acme");
    write_theme(&folder, "acme.brand", &[("index.js", "steal()")]);
    let theme = json!({"source": "./themes/acme"});
    let (loaded, sink) = load(root.path(), &theme, &no_fetch(), &unmanaged());
    let refused = loaded.unwrap_err();
    assert!(
        refused.contains("index.js: a theme or string package holds only JSON"),
        "{refused}"
    );
    assert_eq!(sink.types(), [AuditType::ThemeRejected]);
    assert_eq!(sink.records()[0].code, Some(ErrorCode::InvalidInput));

    fs::remove_file(folder.join("index.js")).unwrap();
    edit_manifest(&folder, |manifest| manifest["engine"] = json!(">=9"));
    let (loaded, sink) = load(root.path(), &theme, &no_fetch(), &unmanaged());
    assert!(loaded.unwrap_err().contains("it needs Qordia >=9"));
    let recorded = sink.records()[0].theme.clone().unwrap();
    assert_eq!(
        recorded.id.as_deref(),
        Some("acme.brand"),
        "its manifest was read"
    );

    let tokens = json!({"overrides": {"color": {"accent": {"$value": "{color.nope}"}}}});
    let (loaded, sink) = load(root.path(), &tokens, &no_fetch(), &unmanaged());
    assert!(loaded.unwrap_err().contains("`{color.nope}` names nothing"));
    assert_eq!(sink.records()[0].theme, None, "the desk names no package");
}

#[test]
fn a_theme_gives_its_strings_and_one_whose_strings_are_not_valid_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("desk/themes/acme");
    let french = ("strings/fr.json", r#"{"qordia.dock.pin": "Épingler"}"#);
    write_theme(&folder, "acme.brand", &[french]);
    edit_manifest(&folder, |manifest| {
        manifest["strings"] = json!("./strings/");
    });
    let theme = json!({"source": "./themes/acme"});
    let (loaded, _) = load(root.path(), &theme, &no_fetch(), &unmanaged());
    let (_, strings) = loaded.unwrap().unwrap();
    let locales: Vec<&str> = strings.iter().map(|(locale, _)| locale.as_str()).collect();
    assert_eq!(locales, ["fr"]);
    assert_eq!(strings[0].1.keys().collect::<Vec<_>>(), ["qordia.dock.pin"]);

    fs::write(folder.join("strings/fr.json"), r#"{"pin": "Épingler"}"#).unwrap();
    let (loaded, sink) = load(root.path(), &theme, &no_fetch(), &unmanaged());
    let refused = loaded.unwrap_err();
    assert!(
        refused.contains("`pin` is not the key of a module's string"),
        "{refused}"
    );
    assert_eq!(sink.types(), [AuditType::ThemeRejected]);
}

#[test]
fn policy_judges_where_a_theme_comes_from_as_a_modules() {
    let root = tempfile::tempdir().unwrap();
    write_theme(&root.path().join("desk/themes/acme"), "acme.brand", &[]);
    let pinned_only = machine_policy(json!({"RequireModuleIntegrity": true}));
    let folder = json!({"source": "./themes/acme"});
    let (loaded, _) = load(root.path(), &folder, &no_fetch(), &pinned_only);
    let refused = loaded.unwrap_err();
    assert!(refused.starts_with("the theme at file:///"), "{refused}");
    assert!(refused.contains("may not run: machine policy, RequireModuleIntegrity"));

    let files = theme_files("acme.brand", &[]);
    let files: Vec<(&str, &[u8])> = files
        .iter()
        .map(|(p, b)| (p.as_str(), b.as_slice()))
        .collect();
    let tgz = packed(&files);
    let theme = json!({"source": TARBALL, "integrity": Integrity::of(&tgz).to_string()});
    let fetch = served_from(TARBALL, &tgz);
    let (loaded, _) = load(root.path(), &theme, &fetch, &pinned_only);
    assert_eq!(
        loaded.unwrap().unwrap().0.package().about().id(),
        "acme.brand"
    );

    // The desk keeps the theme it pins, as it keeps its modules'.
    let (unpacked, copy) = kept(root.path(), &tgz);
    forget_unpinned(&desk_in(root.path(), "theme", &theme), &cache(root.path()))();
    assert!(unpacked.is_dir() && copy.is_file());

    let changed = packed(&files[1..]);
    let (loaded, _) = load(
        root.path(),
        &theme,
        &served_from(TARBALL, &changed),
        &pinned_only,
    );
    fs::remove_dir_all(cache(root.path())).unwrap();
    let (loaded_again, _) = load(
        root.path(),
        &theme,
        &served_from(TARBALL, &changed),
        &pinned_only,
    );
    assert!(loaded.is_ok(), "the desk's copy still matches");
    let tampered = loaded_again.unwrap_err();
    assert!(
        tampered.ends_with("is not the theme the desk pins: it does not match its integrity"),
        "{tampered}"
    );
}
