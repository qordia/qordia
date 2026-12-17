//! Extensions: modules whose program the runtime starts.

use std::path::Path;

use qordia_auth::fakes::MemorySecrets;
use qordia_modules::Registry;
use qordia_modules::{Platform, platform};
use qordia_policy::Policies;
use serde_json::{Value, json};

use crate::loading::{
    ids, listing, load_listed, machine_policy, unmanaged, write_manifest, write_module,
};
use crate::support::no_fetch;

/// Writes an extension with the id `id` in `root/at`, which Node.js runs.
fn write_extension(root: &Path, at: &str, id: &str) {
    write_runs(root, at, id, &json!({"node": "main.js"}));
    write_file(root, &format!("{at}/main.js"));
}

/// Writes an extension with the id `id` in `root/at`, whose `process` is `process`.
fn write_runs(root: &Path, at: &str, id: &str, process: &Value) {
    let module = json!({"id": id, "version": "1.0.0", "engine": "*", "title": id,
        "process": process});
    write_manifest(root, at, &module);
}

fn write_file(root: &Path, at: &str) {
    let file = root.join(at);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "").unwrap();
}

/// The platform of this computer, and another.
fn platforms() -> (Platform, Platform) {
    let here = platform(std::env::consts::OS, std::env::consts::ARCH).unwrap();
    let other = if here == Platform::LinuxX64 {
        Platform::Win32X64
    } else {
        Platform::LinuxX64
    };
    (here, other)
}

/// What a desk in `root/desk` that lists `modules` and `extensions` loads, and why the others
/// were left out.
fn load(root: &Path, modules: &Value, extensions: &Value) -> (Vec<String>, Vec<String>) {
    let (registry, left_out) = loaded_under(root, modules, extensions, &unmanaged());
    (ids(&registry), left_out)
}

/// The same under machine policy `policies`.
fn loaded_under(
    root: &Path,
    modules: &Value,
    extensions: &Value,
    policies: &Policies,
) -> (Registry, Vec<String>) {
    let mut desk = listing(modules);
    desk["extensions"] = extensions.clone();
    let (at, fetch) = (root.join("desk/qordia.json"), no_fetch());
    let secrets = MemorySecrets::default();
    let (_, registry, left_out) = load_listed(&at, &desk, &fetch, None, false, policies, &secrets);
    (registry, left_out)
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

#[test]
fn an_extension_runs_its_binary_for_this_platform_from_the_package_npm_installed_with_it() {
    let root = tempfile::tempdir().unwrap();
    let (here, other) = platforms();
    let bin = json!({"bin": {
        here.to_string(): format!("@acme/pricer-{here}/bin/pricer"),
        other.to_string(): format!("@acme/pricer-{other}/bin/pricer"),
    }});
    // As npm installs it, and as pnpm does, beside the packages it depends on.
    let npm = "desk/node_modules/@acme";
    write_runs(root.path(), &format!("{npm}/pricer"), "acme.pricer", &bin);
    write_file(root.path(), &format!("{npm}/pricer-{here}/bin/pricer"));
    let pnpm = "desk/node_modules/.pnpm/@acme+news@1.0.0/node_modules/@acme";
    write_runs(root.path(), &format!("{pnpm}/news"), "acme.news", &bin);
    write_file(root.path(), &format!("{pnpm}/pricer-{here}/bin/pricer"));
    let nested = "./node_modules/.pnpm/@acme+news@1.0.0/node_modules/@acme/news";
    let extensions = json!([{"source": "@acme/pricer"}, {"source": nested}]);

    let (loaded, left_out) = load(root.path(), &json!([]), &extensions);

    assert!(left_out.is_empty(), "{left_out:?}");
    assert_eq!(loaded, ["acme.pricer", "acme.news"]);
}

#[test]
fn an_extension_without_its_program_on_this_computer_is_left_out() {
    let root = tempfile::tempdir().unwrap();
    let (here, other) = platforms();
    let elsewhere = json!({"bin": { other.to_string(): "./bin/pricer" }});
    write_runs(
        root.path(),
        "desk/extensions/elsewhere",
        "acme.elsewhere",
        &elsewhere,
    );
    let missing = json!({"bin": { here.to_string(): format!("@acme/missing-{here}/bin/pricer") }});
    write_runs(
        root.path(),
        "desk/extensions/missing",
        "acme.missing",
        &missing,
    );
    // Above the desk, where another user of the computer may have put them.
    write_file(
        root.path(),
        &format!("node_modules/@acme/missing-{here}/bin/pricer"),
    );
    write_extension(root.path(), "node_modules/@acme/above", "acme.above");
    write_runs(
        root.path(),
        "desk/extensions/script",
        "acme.script",
        &json!({"node": "main.js"}),
    );
    let extensions = json!([{"source": "./extensions/elsewhere"},
        {"source": "./extensions/missing"}, {"source": "./extensions/script"},
        {"source": "@acme/above"}]);

    let (loaded, left_out) = load(root.path(), &json!([]), &extensions);

    assert!(loaded.is_empty(), "{loaded:?}");
    let beside = "`@acme/above` is not in the node_modules folder beside the desk's manifest";
    let missing = format!(
        "the package `@acme/missing-{here}`, which holds its program for {here}, is not installed"
    );
    let why = [
        beside,
        &format!("it has no program for {here}"),
        &missing,
        "main.js` is not there",
    ];
    for (left, why) in left_out.iter().zip(why) {
        assert!(left.contains(why), "{left_out:?}");
    }
    assert_eq!(left_out.len(), 4);
}

#[test]
fn with_require_module_integrity_no_extension_runs() {
    let root = tempfile::tempdir().unwrap();
    write_extension(root.path(), "desk/node_modules/@acme/pricer", "acme.pricer");
    let policies = machine_policy(json!({"RequireModuleIntegrity": true}));
    let extensions = json!([{"source": "@acme/pricer"}]);

    let (registry, left_out) = loaded_under(root.path(), &json!([]), &extensions, &policies);

    assert_eq!(ids(&registry), Vec::<String>::new());
    assert!(
        left_out[0].contains("RequireModuleIntegrity"),
        "{left_out:?}"
    );
}
