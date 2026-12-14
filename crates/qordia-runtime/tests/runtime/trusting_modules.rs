//! Modules as machine policy lets them run.

use qordia_runtime::Fetched;
use serde_json::json;
use url::Url;

use crate::loading::{ids, load_desk, machine_policy, write_module};
use crate::support::{CannedFetch, no_fetch};

#[test]
fn with_require_module_integrity_only_the_runtimes_own_modules_run() {
    let root = tempfile::tempdir().unwrap();
    let write = |at: &str, id: &str| write_module(root.path(), at, id, "*");
    write("desk/modules/audit", "acme.audit");
    // In development, the one installed beside the desk would come first, but it may not run.
    write("node_modules/@acme/dock", "acme.dock");
    write("runtime/@acme/dock", "acme.own-dock");
    write("node_modules/@acme/clock", "acme.clock");
    let modules = json!([{"source": "./modules/audit"}, {"source": "@acme/dock"},
        {"source": "@acme/clock"}]);
    let policies = machine_policy(json!({"RequireModuleIntegrity": true}));

    let (registry, left_out) = load_desk(root.path(), &modules, &no_fetch(), true, &policies);
    assert_eq!(ids(&registry), ["acme.own-dock"]);
    // The third is the inspector, which this runtime does not have.
    assert_eq!(left_out.len(), 3, "{left_out:?}");
    let refused = " may not run: machine policy, RequireModuleIntegrity: it runs only modules pinned by an integrity hash";
    assert!(left_out[0].ends_with(&format!("/desk/modules/audit/{refused}\n  fix: give the module's .tgz and its integrity in the desk's manifest")), "{left_out:?}");
    assert!(
        left_out[1].contains(&format!("/node_modules/@acme/clock/{refused}")),
        "{left_out:?}"
    );
}

#[test]
fn policy_names_the_modules_a_desk_may_run_and_where_they_come_from() {
    let root = tempfile::tempdir().unwrap();
    write_module(root.path(), "desk/modules/audit", "acme.audit", "*");
    write_module(root.path(), "desk/modules/blotter", "acme.blotter", "*");
    let modules = json!([{"source": "./modules/audit"}, {"source": "./modules/blotter"},
        {"source": "https://modules.other.example/tools/", "permissions": []}]);
    let policies = machine_policy(json!({"AllowedModules": ["acme.audit", "qordia.*"],
        "AllowedModuleRegistries": ["https://modules.acme.example/"],
        "LockedSettings": ["acme.audit.*"]}));

    let (registry, left_out) = load_desk(root.path(), &modules, &no_fetch(), false, &policies);
    assert_eq!(ids(&registry), ["acme.audit"]);
    assert!(registry.is_locked("acme.audit.level"));
    assert!(left_out[0].contains("/desk/modules/blotter/ may not run: machine policy, AllowedModules: it does not allow the module acme.blotter"), "{left_out:?}");
    // Refused before it is fetched: fetching it would fail.
    assert_eq!(
        left_out[1],
        "the module at https://modules.other.example/tools/ may not run: machine policy, \
         AllowedModuleRegistries: it does not allow modules from \
         https://modules.other.example/tools/\n  fix: ask IT to allow it"
    );
    assert_eq!(left_out.len(), 2);
}

#[test]
fn a_module_is_judged_by_where_it_redirects_to() {
    let root = tempfile::tempdir().unwrap();
    let modules = json!([{"source": "https://modules.acme.example/tools/", "permissions": []}]);
    let tools = json!({"id": "acme.tools", "version": "1.0.0", "engine": "*", "title": "Tools",
        "main": "index.js"});
    let redirected = CannedFetch(Ok(Fetched {
        url: Url::parse("https://elsewhere.example/tools/qordia-module.json").unwrap(),
        body: tools.to_string().into_bytes(),
    }));
    let policies =
        machine_policy(json!({"AllowedModuleRegistries": ["https://modules.acme.example/"]}));
    let (registry, left_out) = load_desk(root.path(), &modules, &redirected, false, &policies);
    assert_eq!(ids(&registry), Vec::<String>::new());
    assert_eq!(
        left_out,
        [
            "the module at https://elsewhere.example/tools/ may not run: machine policy, \
          AllowedModuleRegistries: it does not allow modules from \
          https://elsewhere.example/tools/\n  fix: ask IT to allow it"
        ]
    );
}
