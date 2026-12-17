//! Extensions: modules whose program the runtime starts.

use std::path::Path;

use qordia_auth::fakes::MemorySecrets;
use serde_json::{Value, json};

use crate::loading::{ids, listing, load_listed, unmanaged, write_manifest, write_module};
use crate::support::no_fetch;

/// Writes an extension with the id `id` in `root/at`, which Node.js runs.
fn write_extension(root: &Path, at: &str, id: &str) {
    let module = json!({"id": id, "version": "1.0.0", "engine": "*", "title": id,
        "process": {"node": "main.js"}});
    write_manifest(root, at, &module);
}

/// What a desk in `root/desk` that lists `modules` and `extensions` loads, and why the others
/// were left out.
fn load(root: &Path, modules: &Value, extensions: &Value) -> (Vec<String>, Vec<String>) {
    let mut desk = listing(modules);
    desk["extensions"] = extensions.clone();
    let (at, fetch) = (root.join("desk/qordia.json"), no_fetch());
    let secrets = MemorySecrets::default();
    let policies = unmanaged();
    let (_, registry, left_out) = load_listed(&at, &desk, &fetch, None, false, &policies, &secrets);
    (ids(&registry), left_out)
}

#[test]
fn extensions_load_after_the_modules_and_each_list_holds_only_its_own_kind() {
    let root = tempfile::tempdir().unwrap();
    write_module(
        root.path(),
        "desk/node_modules/@acme/audit",
        "acme.audit",
        "*",
    );
    write_extension(root.path(), "desk/node_modules/@acme/pricer", "acme.pricer");
    write_extension(root.path(), "desk/extensions/news", "acme.news");
    write_module(
        root.path(),
        "desk/node_modules/@acme/clock",
        "acme.clock",
        "*",
    );
    let modules = json!([{"source": "@acme/audit"}, {"source": "./extensions/news"}]);
    let extensions = json!([{"source": "@acme/pricer"}, {"source": "@acme/clock"}]);

    let (loaded, left_out) = load(root.path(), &modules, &extensions);

    assert_eq!(loaded, ["acme.audit", "acme.pricer"]);
    assert_eq!(left_out.len(), 2, "{left_out:?}");
    assert!(left_out[0].contains("an extension, which the desk lists in `extensions`"));
    assert!(left_out[1].contains("a web module, which the desk lists in `modules`"));
}
