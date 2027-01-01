//! The programs of native apps on Windows: real ones, found, checked and started by the launcher.
#![cfg(test)]
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use qordia_adapter_bridge::Launcher;
use qordia_auth::fakes::FakeEntropy;
use qordia_core::{AppId, ErrorCode, InstanceId};
use qordia_manifest::{Native, NativePath, Takes};
use qordia_policy::{Policies, Read};
use qordia_runtime::{Became, News, NotStarted, Processes as _};
use serde_json::{Value, json};
use tempfile::TempDir;
use url::Url;

/// A program of Windows that ends at once and shows nothing.
const HOSTNAME: &str = r"C:\Windows\System32\hostname.exe";
/// Writes what it was started with, and where, to the file it is told, and runs on until that goes.
const TELLS: &str = "const fs = require('node:fs'); const [, to, ...rest] = process.argv; \
    fs.writeFileSync(to + '.new', JSON.stringify([rest, process.cwd()])); fs.renameSync(to + '.new', to); \
    setInterval(() => fs.existsSync(to) || process.exit(), 50)";

/// The launcher of a desk in `folder`, on a computer whose policy has `settings`.
fn launcher(folder: &Path, settings: Value) -> Launcher {
    let read = Read {
        machine: Some(settings),
        ..Read::default()
    };
    let rules = Policies::parse(&read).unwrap().native_apps(true);
    let folder = PathBuf::from(
        folder
            .canonicalize()
            .unwrap()
            .to_str()
            .unwrap()
            .replace(r"\\?\", ""),
    );
    let desk = Url::from_file_path(folder.join("qordia.json")).unwrap();
    Launcher::new(Arc::new(FakeEntropy::default()), rules, &desk)
}

fn native(path: NativePath, arguments: &[&str]) -> Native {
    Native {
        path,
        arguments: arguments.iter().map(|&it| it.to_owned()).collect(),
        one: false,
        closes_with_desk: false,
        takes: Takes::Nothing,
    }
}

fn absolute(path: &str) -> Native {
    native(NativePath::Absolute(path.to_owned()), &[])
}

fn instance() -> InstanceId {
    InstanceId::parse("0b8f7a52-3c44-4f0e-8a51-1d2e3f405162").unwrap()
}

/// The next news of the launcher.
fn news(launcher: &Launcher) -> News {
    for _ in 0..400 {
        let news = launcher.news();
        if let [first, ..] = &news[..] {
            return first.clone();
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("no news");
}

fn became(launcher: &Launcher) -> Became {
    match news(launcher) {
        News::Native(id, became) if id == instance() => became,
        other => panic!("{other:?}"),
    }
}

/// Why the launcher does not start `native`.
fn refused(launcher: &Launcher, native: &Native) -> NotStarted {
    launcher.begin(&instance(), native);
    match became(launcher) {
        Became::Refused(why) => why,
        other => panic!("{other:?}"),
    }
}

/// The `node.exe` that is on the path.
fn node() -> String {
    let folders = std::env::var_os("PATH").unwrap();
    let mut files = std::env::split_paths(&folders).map(|folder| folder.join("node.exe"));
    let node = files.find(|file| file.is_file()).unwrap();
    node.to_str().unwrap().to_owned()
}

fn folder() -> TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn a_program_gets_its_arguments_as_the_manifest_has_them_and_its_end_is_heard_of() {
    let folder = folder();
    let told = folder.path().join("told.json");
    let hard = [
        "two words",
        r#"a "quoted" word"#,
        r"C:\ends in\",
        "",
        "&calc|%PATH%",
    ];
    let mut arguments = vec!["-e", TELLS, told.to_str().unwrap()];
    arguments.extend(hard);
    let launcher = launcher(folder.path(), json!({}));
    launcher.begin(
        &instance(),
        &native(NativePath::Absolute(node()), &arguments),
    );
    let Became::Started(path) = became(&launcher) else {
        panic!("it starts")
    };
    assert!(path.to_ascii_lowercase().ends_with(r"\node.exe"), "{path}");
    let text = (0..400).find_map(|_| {
        std::thread::sleep(Duration::from_millis(25));
        std::fs::read_to_string(&told).ok()
    });
    let got: (Vec<String>, PathBuf) = serde_json::from_str(&text.unwrap()).unwrap();
    assert_eq!(got.0, hard);
    assert_eq!(Some(got.1.as_path()), Path::new(&path).parent());
    assert_eq!(launcher.news(), [], "it runs");
    std::fs::remove_file(&told).unwrap();
    assert_eq!(became(&launcher), Became::Ended);
}

#[test]
fn a_program_can_be_ended() {
    let folder = folder();
    let launcher = launcher(folder.path(), json!({}));
    let waits = native(
        NativePath::Absolute(node()),
        &["-e", "setInterval(() => {}, 1000)"],
    );
    launcher.begin(&instance(), &waits);
    assert!(matches!(became(&launcher), Became::Started(_)));
    launcher.end(&instance());
    assert_eq!(became(&launcher), Became::Ended);
}

#[test]
fn a_program_that_is_not_there_or_not_allowed_does_not_start_and_says_why() {
    let folder = folder();
    let open = launcher(folder.path(), json!({}));
    let nothing = folder.path().join("nothing.exe");
    let missing = refused(&open, &absolute(nothing.to_str().unwrap()));
    assert_eq!(missing.code, ErrorCode::NotFound);
    assert!(missing.reason.contains("nothing.exe"), "{missing:?}");
    let unknown = NativePath::Registered("no-such-program.exe".to_owned());
    assert_eq!(
        refused(&open, &native(unknown, &[])).code,
        ErrorCode::NotFound
    );
    let cmd = refused(&open, &absolute(r"C:\Windows\System32\cmd.exe"));
    assert_eq!(cmd.code, ErrorCode::PermissionDenied, "{cmd:?}");

    let off = launcher(folder.path(), json!({ "NativeAppsEnabled": false }));
    let why = refused(&off, &absolute(HOSTNAME));
    assert_eq!(why.code, ErrorCode::PermissionDenied);
    assert!(why.reason.contains("NativeAppsEnabled"), "{why:?}");
    let listed = json!({ "AllowedNativeApps": [r"C:\Tools\", "publisher:Nobody at all"] });
    let why = refused(&launcher(folder.path(), listed), &absolute(HOSTNAME));
    assert_eq!(why.code, ErrorCode::PermissionDenied);
    assert!(why.reason.contains("AllowedNativeApps"), "{why:?}");
}

#[test]
fn policy_allows_a_program_by_its_folder_or_by_who_signed_it() {
    let folder = folder();
    let node = node();
    let version = native(NativePath::Absolute(node.clone()), &["--version"]);
    let inside = Path::new(&node).canonicalize().unwrap();
    let inside = inside.parent().unwrap().to_str().unwrap();
    let inside = format!(r"{}\", inside.replace(r"\\?\", ""));
    for entry in [inside.as_str(), "publisher:OpenJS Foundation"] {
        let listed = json!({ "AllowedNativeApps": [entry] });
        let launcher = launcher(folder.path(), listed);
        launcher.check(&AppId::parse("node").unwrap(), &version);
        let found = news(&launcher);
        assert!(
            matches!(found, News::Checked(_, None)),
            "{entry}: {found:?}"
        );
    }
}

#[test]
fn a_program_of_the_desk_starts_from_its_folder_and_from_nowhere_a_link_leads() {
    let (desk, elsewhere) = (folder(), folder());
    std::fs::create_dir(desk.path().join("tools")).unwrap();
    for into in [&desk.path().join("tools"), elsewhere.path()] {
        std::fs::copy(HOSTNAME, into.join("risk.exe")).unwrap();
    }
    let launcher = launcher(desk.path(), json!({}));
    let own = |path: &str| {
        let url = Url::from_file_path(desk.path().join(path)).unwrap();
        native(NativePath::InDesk(url), &[])
    };
    launcher.begin(&instance(), &own("tools/risk.exe"));
    assert!(matches!(became(&launcher), Became::Started(_)));
    assert_eq!(became(&launcher), Became::Ended);

    let made = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([desk.path().join("linked"), elsewhere.path().to_owned()])
        .output();
    assert!(made.unwrap().status.success());
    let why = refused(&launcher, &own("linked/risk.exe"));
    assert_eq!(why.code, ErrorCode::PermissionDenied);
    assert!(why.reason.contains("out of the desk's folder"), "{why:?}");
}
