//! What a desk's manifest names on this computer, as the runtime reads it: what `qordia package`
//! copies, and what `qordia validate` reports.

use qordia_manifest::{
    AppSource, Issue, Manifest, ModuleEntry, ModuleSource, Native, NativePath, key_path,
    ships_with_runtime,
};
use serde::Serialize;
use url::Url;

/// A desk's manifest: what is wrong with it, or what it needs of this computer.
#[derive(Debug, Default, Serialize)]
pub(crate) struct Desk {
    /// Each problem; while there is one, the rest are empty.
    issues: Vec<Found>,
    /// Its `platform.id`.
    id: String,
    /// Its `platform.name`.
    name: String,
    /// The files, and folders ending in `/`, of this computer that it names.
    local: Vec<Local>,
    /// The npm packages it names that the runtime does not hold.
    packages: Vec<Package>,
    /// The ids of the endpoints that its agents may not reach, as it is loaded from the network.
    unreachable: Vec<String>,
    /// Whether it has native apps, whose programs only the runtime can look for.
    natives: bool,
}

/// A problem, at the JSON path `path`.
#[derive(Debug, Serialize)]
pub(crate) struct Found {
    path: String,
    problem: String,
    fix: String,
}

impl Found {
    pub(crate) fn new(path: &str, problem: &str, fix: &str) -> Self {
        let (path, problem, fix) = (path.to_owned(), problem.to_owned(), fix.to_owned());
        Self { path, problem, fix }
    }
}

impl From<&Issue> for Found {
    fn from(issue: &Issue) -> Self {
        Self::new(&issue.path, &issue.problem, &issue.fix)
    }
}

/// A file or folder, at the JSON path `path`, as a `file:` URL.
#[derive(Debug, Serialize)]
struct Local {
    path: String,
    url: String,
    /// The page that an app's folder opens at, or the program that starts from it, as a `file:` URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    entry: Option<String>,
    /// Whether the folder is a program's, which may need the npm packages in it.
    program: bool,
}

/// An npm package, at the JSON path `path`.
#[derive(Debug, Serialize)]
struct Package {
    path: String,
    name: String,
}

/// The manifest `bytes`, read as the runtime reads it from `location`.
pub(crate) fn desk(bytes: &[u8], location: &Url) -> Desk {
    match qordia_manifest::parse(bytes, location) {
        Ok(manifest) => named(&manifest),
        Err(error) => Desk {
            issues: error.issues().iter().map(Found::from).collect(),
            ..Desk::default()
        },
    }
}

/// The problems of the module manifest `bytes`, read as the runtime reads it from `location`.
pub(crate) fn module_issues(bytes: &[u8], location: &Url) -> Vec<Found> {
    let Err(error) = qordia_modules::parse(bytes, location) else {
        return Vec::new();
    };
    error.issues().iter().map(Found::from).collect()
}

/// What `manifest` names, in the order it names them.
fn named(manifest: &Manifest) -> Desk {
    let mut desk = Desk {
        id: manifest.desk_id().to_owned(),
        name: manifest.platform().name.clone(),
        unreachable: unreachable(manifest),
        ..Desk::default()
    };
    if let Some(icon) = &manifest.platform().icon {
        desk.file("platform.icon".to_owned(), icon);
    }
    for (i, app) in manifest.apps().iter().enumerate() {
        match &app.source {
            AppSource::Bundle { root, entry } => {
                desk.bundle(format!("apps[{i}].details.url"), root, entry);
            }
            AppSource::Native(native) => {
                desk.natives = true;
                desk.program(format!("apps[{i}].details.path"), native);
            }
            AppSource::Remote(_) | AppSource::Bridge => {}
        }
    }
    for (i, category) in manifest.categories().iter().enumerate() {
        if let Some(icon) = &category.icon {
            desk.file(format!("categories[{i}].icon"), icon);
        }
    }
    for (i, entry) in manifest.modules().iter().enumerate() {
        desk.module(&format!("modules[{i}]"), entry, true);
    }
    for (i, entry) in manifest.extensions().iter().enumerate() {
        desk.module(&format!("extensions[{i}]"), entry, false);
    }
    if let Some(source) = &manifest.theme().source {
        desk.source("theme.source".to_owned(), source, false);
    }
    for (i, source) in manifest.strings().iter().enumerate() {
        desk.source(format!("strings[{i}].source"), source, false);
    }
    if let Some(team) = manifest.team() {
        desk.file("team.source".to_owned(), &team.file.url);
        for (role, file) in &team.roles {
            desk.file(
                format!("{}.source", key_path("team.roles", role)),
                &file.url,
            );
        }
    }
    desk
}

fn unreachable(manifest: &Manifest) -> Vec<String> {
    let endpoints = manifest.endpoints().iter();
    let kept = endpoints.filter(|endpoint| manifest.is_kept_from(endpoint));
    kept.map(|endpoint| endpoint.id.clone()).collect()
}

impl Desk {
    /// The file at `url`, if it is on this computer.
    fn file(&mut self, path: String, url: &Url) {
        if url.scheme() == "file" {
            let url = url.to_string();
            self.local.push(Local {
                path,
                url,
                entry: None,
                program: false,
            });
        }
    }

    /// An app's folder, `root`, which opens at `entry`.
    fn bundle(&mut self, path: String, root: &Url, entry: &str) {
        let entry = root
            .join(entry.trim_start_matches('/'))
            .ok()
            .map(|mut page| {
                page.set_query(None);
                page.set_fragment(None);
                page.into()
            });
        let url = root.to_string();
        self.local.push(Local {
            path,
            url,
            entry,
            program: false,
        });
    }

    /// The folder of the program of `native`, if that is in the desk's: it may need the files beside it.
    fn program(&mut self, path: String, native: &Native) {
        if let NativePath::InDesk(program) = &native.path
            && let Ok(folder) = program.join("./")
        {
            let (url, entry) = (folder.into(), Some(program.to_string()));
            self.local.push(Local {
                path,
                url,
                entry,
                program: true,
            });
        }
    }

    /// The module or extension that `entry`, at `path`, lists, and the icons it gives its dock items.
    fn module(&mut self, path: &str, entry: &ModuleEntry, own: bool) {
        self.source(format!("{path}.source"), &entry.source, own);
        for (item, icon) in &entry.icons {
            self.file(key_path(&format!("{path}.icons"), item), icon);
        }
    }

    /// Where a package comes from: of the modules the runtime ships, if `own` may be, none.
    fn source(&mut self, path: String, source: &ModuleSource, own: bool) {
        match source {
            ModuleSource::Package(name) if own && ships_with_runtime(name) => {}
            ModuleSource::Package(name) => {
                let name = name.clone();
                self.packages.push(Package { path, name });
            }
            ModuleSource::Folder(url) | ModuleSource::Pinned { tarball: url, .. } => {
                self.file(path, url);
            }
            ModuleSource::Remote(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::tests::strings;

    fn read(manifest: &Value, at: &str) -> Value {
        let bytes = manifest.to_string();
        let desk = desk(bytes.as_bytes(), &Url::parse(at).unwrap());
        serde_json::to_value(desk).unwrap()
    }

    fn app(id: &str, url: &str) -> Value {
        json!({ "appId": id, "title": id, "type": "web", "details": { "url": url } })
    }

    #[test]
    fn a_desk_names_its_apps_folders_and_the_packages_the_runtime_lacks() {
        let manifest = json!({
            "platform": { "id": "d", "name": "D", "icon": "icon.png" },
            "apps": [app("a", "apps/a/dist/index.html?x=1#y"), app("b", "https://b.example/")],
            "categories": [
                { "name": "news" },
                { "name": "orders", "icon": "icons/orders.svg" },
                { "name": "charts", "icon": "https://icons.example/charts.svg" }
            ],
            "modules": [
                { "source": "@qordia/dock", "icons": { "qordia.dock.menu": "icons/menu.svg" } },
                { "source": "./modules/log" },
                { "source": "@acme/audit" },
                { "source": "@qordia/inspector" }
            ],
            "theme": { "source": "@acme/theme" }
        });
        let desk = read(&manifest, "file:///C:/desk/qordia.json");
        assert_eq!(
            (&desk["issues"], &desk["id"], &desk["name"]),
            (&json!([]), &json!("d"), &json!("D"))
        );
        let local = [
            ("platform.icon", "file:///C:/desk/icon.png"),
            ("apps[0].details.url", "file:///C:/desk/apps/a/dist/"),
            ("categories[1].icon", "file:///C:/desk/icons/orders.svg"),
            (
                "modules[0].icons[\"qordia.dock.menu\"]",
                "file:///C:/desk/icons/menu.svg",
            ),
            ("modules[1].source", "file:///C:/desk/modules/log/"),
        ];
        let paths: Vec<(&str, &str)> = desk["local"]
            .as_array()
            .unwrap()
            .iter()
            .map(|l| (l["path"].as_str().unwrap(), l["url"].as_str().unwrap()))
            .collect();
        assert_eq!(paths, local);
        let entry = &desk["local"][1]["entry"];
        assert_eq!(entry, "file:///C:/desk/apps/a/dist/index.html");
        let packages = json!([
            { "path": "modules[2].source", "name": "@acme/audit" },
            { "path": "theme.source", "name": "@acme/theme" }
        ]);
        assert_eq!(desk["packages"], packages);
    }

    #[test]
    fn a_native_app_of_the_desks_own_names_the_folder_of_its_program() {
        let native = |id: &str, path: &str| {
            let details = json!({ "path": path });
            json!({ "appId": id, "title": id, "type": "native", "details": details })
        };
        let manifest = json!({
            "platform": { "id": "d", "name": "D" },
            "apps": [native("risk", "./tools/risk/risk.exe"), native("excel", "excel.exe")],
        });
        let desk = read(&manifest, "file:///C:/desk/qordia.json");
        let local = json!([{
            "path": "apps[0].details.path",
            "url": "file:///C:/desk/tools/risk/",
            "entry": "file:///C:/desk/tools/risk/risk.exe",
            "program": true,
        }]);
        assert_eq!(desk["local"], local);
        assert_eq!(desk["natives"], true);
    }

    #[test]
    fn a_desk_from_the_network_reaches_no_endpoint_on_this_computer() {
        let model = |id: &str, url: &str| json!({ "id": id, "kind": "model", "url": url, "auth": { "type": "none" } });
        let endpoints = [
            model("ollama", "http://localhost:11434/v1/"),
            model("acme", "https://models.acme.example/"),
        ];
        let manifest = json!({
            "platform": { "id": "d", "name": "D" },
            "apps": [],
            "agents": { "endpoints": endpoints }
        });
        let here = read(&manifest, "file:///C:/desk/qordia.json");
        assert_eq!(here["unreachable"], json!([]));
        let published = read(&manifest, "https://desks.example/d/qordia.json");
        assert_eq!(published["unreachable"], json!(["ollama"]));
    }

    #[test]
    fn a_modules_manifest_gives_its_problems() {
        let module = json!({
            "id": "acme.pricer", "version": "0.1.0", "engine": "*", "title": "Pricer",
            "process": { "node": "main.js" }
        });
        let at = Url::parse("file:///C:/desk/extensions/pricer/qordia-module.json").unwrap();
        assert!(module_issues(module.to_string().as_bytes(), &at).is_empty());
        let wrong = json!({ "id": "Acme", "version": "0.1.0", "engine": "*", "title": "P" });
        let issues = module_issues(wrong.to_string().as_bytes(), &at);
        assert!(issues.iter().any(|issue| issue.path == "id"), "{issues:?}");
    }

    #[test]
    fn a_desk_with_problems_gives_them_alone() {
        let manifest = json!({
            "platform": { "id": "d", "name": "D" },
            "apps": [app("a", "apps/a/index.html")],
            "extensions": [{ "source": "./extensions/pricer" }]
        });
        let desk = read(&manifest, "https://desks.example/d/qordia.json");
        assert_eq!(desk["local"], json!([]));
        assert_eq!(strings(&desk["issues"], "path"), ["extensions"]);
    }
}
