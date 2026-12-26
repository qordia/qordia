//! Qordia's own modules ship with the runtime, and work with its version.

use std::path::Path;

use qordia_manifest::{FIRST_PARTY, INSPECTOR, ships_with_runtime};
use serde_json::Value;
use tauri::test::MockRuntime;
use url::Url;

#[test]
fn each_first_party_module_ships_with_the_runtime_and_works_with_its_version() {
    let context: tauri::Context<MockRuntime> = crate::context();
    let version = &context.package_info().version;
    let shell = Path::new(env!("CARGO_MANIFEST_DIR"));
    // The generated context leaves out what only the bundler reads.
    let config = std::fs::read_to_string(shell.join("tauri.conf.json")).unwrap();
    let config: Value = serde_json::from_str(&config).unwrap();
    let resources = &config["bundle"]["resources"];
    let modules = shell.join("../../../modules").canonicalize().unwrap();
    for package in FIRST_PARTY.into_iter().chain([INSPECTOR]) {
        let name = package.strip_prefix("@qordia/").unwrap();
        let folder = Url::from_directory_path(modules.join(name)).unwrap();
        let manifest = folder.join("qordia-module.json").unwrap();
        let bytes = std::fs::read(manifest.to_file_path().unwrap()).unwrap();
        let module = qordia_modules::parse(&bytes, &manifest).unwrap();
        assert!(
            qordia_modules::admits(&module.engine, version),
            "{package}: {}",
            module.engine
        );
        let npm = std::fs::read_to_string(modules.join(name).join("package.json")).unwrap();
        let npm: Value = serde_json::from_str(&npm).unwrap();
        assert_eq!(npm["version"], module.version.to_string(), "{package}");
        let main = folder.make_relative(module.script().unwrap()).unwrap();
        let icons = module.contributes.dock_items.iter().filter_map(|item| {
            let icon = item.icon.as_ref()?;
            Some(folder.make_relative(icon).unwrap())
        });
        for file in ["qordia-module.json".to_owned(), main]
            .into_iter()
            .chain(icons)
        {
            let shipped = &resources[format!("../../../modules/{name}/{file}")];
            assert_eq!(
                shipped,
                &format!("modules/{package}/{file}"),
                "{package}: {file}"
            );
        }
    }
    // And none other, as the CLI takes the desk to need nothing installed for these.
    for shipped in resources.as_object().unwrap().values() {
        let shipped = shipped.as_str().unwrap();
        if let Some(path) = shipped.strip_prefix("modules/") {
            let package = path.splitn(3, '/').take(2).collect::<Vec<_>>().join("/");
            assert!(ships_with_runtime(&package), "{shipped}");
        }
    }
}
