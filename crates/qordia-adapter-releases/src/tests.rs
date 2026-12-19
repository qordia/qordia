use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use qordia_releases::fakes::{check_store, release};
use tempfile::TempDir;

use super::*;

const PROGRAM: &str = "Qordia.app/Contents/MacOS/qordia-shell";

/// A store of the user's folder alone, in a new folder, and that folder.
fn store() -> (FolderStore, TempDir) {
    let user = tempfile::tempdir().unwrap();
    (FolderStore::new(user.path().to_owned(), None), user)
}

fn mine(major: u64) -> Kept {
    Kept {
        version: Version::new(major, 0, 0),
        keeper: Keeper::User,
    }
}

fn runtimes(user: &TempDir) -> PathBuf {
    user.path().join(RUNTIMES)
}

#[test]
fn it_passes_the_store_contract() {
    let (user, install) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let theirs = release(Version::new(0, 9, 0));
    FolderStore::new(install.path().to_owned(), None)
        .keep(&theirs)
        .unwrap();
    let store = FolderStore::new(user.path().to_owned(), Some(install.path().to_owned()));
    check_store(&store, &theirs).unwrap();
}

#[test]
fn a_copy_that_is_not_whole_says_why() {
    let (store, user) = store();
    store.keep(&release(Version::new(1, 0, 0))).unwrap();
    let copy = runtimes(&user).join("1.0.0");
    let why = || store.listing(&mine(1)).unwrap().unwrap_err();
    let signature = copy.join("qordia-runtime.json.jws");
    fs::write(&signature, vec![b'j'; Limit::SignatureBytes.max() + 1]).unwrap();
    let most = Limit::SignatureBytes.max();
    assert_eq!(
        why(),
        format!("its qordia-runtime.json.jws is over {most} bytes")
    );
    fs::remove_file(&signature).unwrap();
    assert_eq!(why(), "it lacks its qordia-runtime.json.jws");
    fs::write(&signature, b"jws").unwrap();
    fs::remove_dir_all(copy.join("runtime")).unwrap();
    assert_eq!(why(), "it lacks its runtime");
}

#[test]
fn only_a_folder_named_as_a_version_is_a_copy_and_what_a_keep_left_is_swept() {
    let (store, user) = store();
    let runtimes = runtimes(&user);
    for folder in ["1.0.0", ".keeping-1-0", ".removing-1-1", "latest"] {
        fs::create_dir_all(runtimes.join(folder)).unwrap();
    }
    fs::write(runtimes.join("2.0.0"), b"").unwrap();
    assert_eq!(store.kept().unwrap(), [mine(1)]);
    copies::sweep(&runtimes, Duration::from_hours(1));
    assert!(
        runtimes.join(".keeping-1-0").exists(),
        "a keep that may still run"
    );
    copies::sweep(&runtimes, Duration::ZERO);
    let left: Vec<_> = fs::read_dir(&runtimes)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left.len(), 3, "{left:?}");
    assert!(
        runtimes.join("latest").exists(),
        "a folder of another's is kept"
    );
}

#[test]
fn a_fact_whose_time_cannot_be_read_counts_as_written_and_an_overfull_folder_is_not_read() {
    let (store, user) = store();
    let verified = user.path().join("facts/verified");
    fs::create_dir_all(&verified).unwrap();
    fs::write(verified.join("1.0.0"), b"").unwrap();
    let facts = store.facts(UpdateChannel::Stable).unwrap();
    let written = facts.verified.get(&Version::new(1, 0, 0)).unwrap();
    // After 2026, as the file was written now.
    assert!(
        *written > Timestamp::from_millis(1_767_225_600_000),
        "{written:?}"
    );
    let bad = user.path().join("facts/bad");
    fs::create_dir_all(&bad).unwrap();
    let most = Limit::RuntimeStoreEntries.max();
    for at in 0..=most {
        fs::write(bad.join(format!("note-{at}")), b"").unwrap();
    }
    let StoreError(error) = store.facts(UpdateChannel::Stable).unwrap_err();
    assert!(
        error.ends_with(&format!("holds over {most} entries")),
        "{error}"
    );
}

#[test]
fn a_program_is_found_only_inside_its_copy() {
    let (store, _user) = store();
    store.keep(&release(Version::new(1, 0, 0))).unwrap();
    assert!(store.program(&mine(1), PROGRAM).unwrap().is_file());
    assert!(store.program(&mine(1), "../qordia-runtime.json").is_err());
    assert!(store.program(&mine(2), PROGRAM).is_err());
    let theirs = Kept {
        keeper: Keeper::Installer,
        ..mine(1)
    };
    assert!(store.program(&theirs, PROGRAM).is_err());
}

#[test]
fn a_file_whose_path_is_not_plain_is_never_written() {
    let (store, user) = store();
    for path in ["../out", "/out", "a//b", "a/./b"] {
        let mut release = release(Version::new(1, 0, 0));
        release.files[0].path = path.to_owned();
        assert!(store.keep(&release).is_err(), "{path}");
    }
    assert_eq!(store.kept().unwrap(), []);
    assert_eq!(fs::read_dir(runtimes(&user)).unwrap().count(), 0);
    assert!(!user.path().join("out").exists());
}

#[cfg(unix)]
#[test]
fn a_program_may_run_and_a_link_is_not_a_file_of_a_copy() {
    use std::os::unix::fs::PermissionsExt;

    let (store, user) = store();
    store.keep(&release(Version::new(1, 0, 0))).unwrap();
    let contents = runtimes(&user).join("1.0.0/runtime/Qordia.app/Contents");
    let runs = |path: PathBuf| fs::metadata(path).unwrap().permissions().mode() & 0o111;
    assert_eq!(runs(contents.join("MacOS/qordia-shell")), 0o111);
    assert_eq!(runs(contents.join("Info.plist")), 0);
    std::os::unix::fs::symlink("/etc/hosts", contents.join("hosts")).unwrap();
    let why = store.listing(&mine(1)).unwrap().unwrap_err();
    assert_eq!(why, "its Qordia.app/Contents/hosts is not a regular file");
}

#[test]
fn the_lowest_facts_of_a_kind_are_forgotten() {
    let (store, user) = store();
    let most = u64::try_from(Limit::RuntimeVersions.max()).unwrap();
    for patch in 0..=most.saturating_add(1) {
        let up = Fact::Up(Version::new(0, 0, patch));
        store.record(&up, Timestamp::from_millis(patch)).unwrap();
    }
    let up = fs::read_dir(user.path().join("facts/up")).unwrap();
    assert_eq!(up.count(), Limit::RuntimeVersions.max() + 1);
    let facts = store.facts(UpdateChannel::Stable).unwrap();
    assert!(!facts.up.contains_key(&Version::new(0, 0, 0)));
    assert_eq!(fs::read_dir(user.path().join("facts")).unwrap().count(), 1);
}

#[test]
fn a_folder_of_copies_that_cannot_be_read_is_passed_over() {
    let (user, install) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(install.path().join(RUNTIMES), b"not a folder").unwrap();
    let store = FolderStore::new(user.path().to_owned(), Some(install.path().to_owned()));
    store.keep(&release(Version::new(1, 0, 0))).unwrap();
    assert_eq!(store.kept().unwrap(), [mine(1)]);
}

#[test]
#[cfg(windows)]
fn an_installer_keeps_runtimes_beside_the_launcher_unless_that_is_the_users_folder() {
    let (user, installed) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let launcher = |folder: &TempDir| folder.path().join("qordia-launcher.exe");
    let found = installer_folder(&launcher(&installed), user.path());
    assert_eq!(found.as_deref(), Some(installed.path()));
    assert_eq!(installer_folder(&launcher(&user), user.path()), None);
}
