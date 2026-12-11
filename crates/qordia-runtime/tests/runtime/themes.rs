//! The theme a desk loads as it starts: from a folder or a pinned `.tgz`, refused when it holds
//! code, does not resolve, or comes from where policy does not allow, and recorded either way.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use qordia_audit::fakes::{RecordedAudit, recorded};
use qordia_auth::fakes::MemorySecrets;
use qordia_core::ErrorCode;
use qordia_manifest::{Integrity, Manifest};
use qordia_policy::Policies;
use qordia_runtime::{ModuleFolders, Oversight, forget_unpinned, load_theme};
use qordia_theme::{
    Listed, MANIFEST_FILE, MemoryTheme, ThemeFile, ThemeSource, ThemeStack, default_files,
};
use qordia_types::audit_event_v1::AuditType;
use serde_json::{Value, json};

use crate::auditing::clock;
use crate::loading::{VERSION, listing, machine_policy, manifest_at, unmanaged};
use crate::pinning::{cache, kept, packed, served_from};
use crate::support::{CannedFetch, no_fetch, now};

const TARBALL: &str = "https://themes.acme.example/brand/-/brand-1.2.0.tgz";

/// Qordia's default theme, its manifest changed by `edit`.
pub(crate) fn default_with(edit: impl FnOnce(&mut Value)) -> MemoryTheme {
    let mut files = default_files();
    let at = ThemeFile::parse(MANIFEST_FILE).unwrap();
    let mut manifest: Value =
        serde_json::from_slice(&files.read(&at, usize::MAX).unwrap()).unwrap();
    edit(&mut manifest);
    files.insert(MANIFEST_FILE, manifest.to_string());
    files
}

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

/// The manifest of a desk in `root/desk` with no apps or modules, which gives `theme`.
fn desk_in(root: &Path, theme: &Value) -> Manifest {
    let mut desk = listing(&json!([]));
    desk["theme"] = theme.clone();
    manifest_at(&root.join("desk/qordia.json"), &desk)
}

/// What the desk of [`desk_in`] loads through `fetch` under `policies`, and what its auditor
/// recorded.
fn load(
    root: &Path,
    theme: &Value,
    fetch: &CannedFetch,
    policies: &Policies,
) -> (Result<Option<ThemeStack>, String>, Arc<RecordedAudit>) {
    let manifest = desk_in(root, theme);
    let (audit, sink) = recorded(clock());
    let oversight = Oversight {
        policies,
        audit: &audit,
    };
    let pinned = cache(root);
    let folders = ModuleFolders {
        own: None,
        pinned: Some(&pinned),
    };
    let (secrets, version) = (MemorySecrets::default(), VERSION);
    let loading = load_theme(&manifest, &version, fetch, folders, oversight, &secrets);
    (now(loading), sink)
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
    let loaded = loaded.unwrap().unwrap();
    assert_eq!(loaded.package().id(), "acme.brand");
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
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(folder.join("qordia-theme.json")).unwrap()).unwrap();
    manifest["engine"] = json!(">=9");
    fs::write(folder.join("qordia-theme.json"), manifest.to_string()).unwrap();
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
    assert_eq!(loaded.unwrap().unwrap().package().id(), "acme.brand");

    // The desk keeps the theme it pins, as it keeps its modules'.
    let (unpacked, copy) = kept(root.path(), &tgz);
    forget_unpinned(&desk_in(root.path(), &theme), &cache(root.path()))();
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
