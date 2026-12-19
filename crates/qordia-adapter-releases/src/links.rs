//! Who opens `qordia://` links on Windows (ADR 0021). The MSI registers the launcher it installs,
//! as `"<folder>\qordia-launcher.exe" "%1"`, for the user or for every user; a runtime started
//! directly leaves links to it.

use std::path::Path;

use qordia_runtime::LINK_SCHEME;
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE};

/// The launcher's program.
const LAUNCHER: &str = "qordia-launcher.exe";

/// Whether a launcher installed here opens `qordia://` links, for this user or for every user, so
/// that a runtime started directly does not take them.
#[must_use]
pub fn links_open_launcher() -> bool {
    opens_launcher(CURRENT_USER) || opens_launcher(LOCAL_MACHINE)
}

/// Where a launcher installed for every user opens `qordia://` links, removes this user's
/// registration of another program, which would come first, such as one a runtime started directly
/// made, or one whose program is gone.
///
/// # Errors
///
/// When that registration cannot be removed.
pub fn leave_links_to_launcher() -> Result<(), String> {
    leave_links_in(CURRENT_USER, LOCAL_MACHINE)
}

/// What [`leave_links_to_launcher`] does, with this user's registrations under `user` and every
/// user's under `machine`.
fn leave_links_in(user: &Key, machine: &Key) -> Result<(), String> {
    let links = links();
    if opens_launcher(user) || !opens_launcher(machine) || user.open(&links).is_err() {
        return Ok(());
    }
    let removed = user.remove_tree(&links);
    removed.map_err(|error| format!("cannot remove this user's qordia:// links: {error}"))
}

/// Where the registration of `qordia://` is, under a hive.
fn links() -> String {
    format!(r"Software\Classes\{LINK_SCHEME}")
}

/// Whether the registration under `hive` opens a launcher that is there. One that cannot be read
/// opens none.
fn opens_launcher(hive: &Key) -> bool {
    let command = hive.open(format!(r"{}\shell\open\command", links()));
    let Ok(line) = command.and_then(|command| command.get_string("")) else {
        return false;
    };
    let program = Path::new(line.split('"').nth(1).unwrap_or_default());
    let named = program
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(LAUNCHER));
    named && program.is_file()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::unique;

    /// A key of its own under the user's, removed once the test ends, with stand-ins for the
    /// hives under it, and a folder for the programs they register.
    struct Hives {
        root: String,
        programs: TempDir,
    }

    impl Hives {
        fn new() -> Self {
            Self {
                root: format!(r"Software\{}", unique("Qordia-test-links-")),
                programs: tempfile::tempdir().unwrap(),
            }
        }

        fn hive(&self, name: &str) -> Key {
            CURRENT_USER
                .create(format!(r"{}\{name}", self.root))
                .unwrap()
        }

        /// Registers `program`, which is created, under the hive `name`.
        fn register(&self, name: &str, program: &str) {
            let path = self.programs.path().join(program);
            fs::write(&path, b"").unwrap();
            let command = format!(r"{}\shell\open\command", links());
            let command = self.hive(name).create(command).unwrap();
            command
                .set_string("", format!("\"{}\" \"%1\"", path.display()))
                .unwrap();
        }

        /// Whether the user's registration is still there, once links are left to a launcher.
        fn users_kept(&self) -> bool {
            leave_links_in(&self.hive("user"), &self.hive("machine")).unwrap();
            self.hive("user").open(links()).is_ok()
        }
    }

    impl Drop for Hives {
        fn drop(&mut self) {
            let _ignored = CURRENT_USER.remove_tree(&self.root);
        }
    }

    #[test]
    fn a_launcher_that_is_there_opens_links_and_a_runtime_does_not() {
        let hives = Hives::new();
        assert!(
            !opens_launcher(&hives.hive("user")),
            "nothing is registered"
        );
        hives.register("user", "qordia-shell.exe");
        assert!(!opens_launcher(&hives.hive("user")));
        hives.register("user", "Qordia-Launcher.exe");
        assert!(opens_launcher(&hives.hive("user")));
        fs::remove_file(hives.programs.path().join("Qordia-Launcher.exe")).unwrap();
        assert!(!opens_launcher(&hives.hive("user")), "the launcher is gone");
    }

    #[test]
    fn the_users_own_links_go_only_where_a_launcher_for_every_user_opens_them() {
        let hives = Hives::new();
        hives.register("user", "qordia-shell.exe");
        assert!(hives.users_kept(), "no launcher is installed");
        hives.register("machine", LAUNCHER);
        assert!(!hives.users_kept());
        assert!(hives.hive("machine").open(links()).is_ok());

        let mine = Hives::new();
        mine.register("machine", LAUNCHER);
        mine.register("user", LAUNCHER);
        assert!(mine.users_kept(), "a launcher installed for the user");
    }
}
