//! The program behind an agent's connection, as far as the desk can tell.

/// What runs other programs and says nothing of who had it do so: shells and interpreters.
const RUNNERS: [&str; 38] = [
    "bash",
    "bun",
    "bunx",
    "cmd",
    "cscript",
    "dash",
    "deno",
    "dotnet",
    "fish",
    "java",
    "javaw",
    "mshta",
    "node",
    "npm",
    "npx",
    "nu",
    "perl",
    "php",
    "pnpm",
    "powershell",
    "pwsh",
    "py",
    "python",
    "python_d",
    "pythonw",
    "pythonw_d",
    "pyw",
    "regsvr32",
    "ruby",
    "rubyw",
    "rundll32",
    "sh",
    "uv",
    "uvx",
    "wscript",
    "wsl",
    "yarn",
    "zsh",
];

/// What starts whatever its user or the system tells it to: the desktop, services and terminals.
/// Windows' own are listed too, in case its folder is not called `Windows`.
const STARTERS: [&str; 19] = [
    "alacritty",
    "conemu",
    "conemuc",
    "conhost",
    "explorer",
    "hyper",
    "kitty",
    "mintty",
    "openconsole",
    "services",
    "svchost",
    "tabby",
    "taskhostw",
    "userinit",
    "warp",
    "wezterm",
    "wezterm-gui",
    "windowsterminal",
    "wininit",
];

/// What may follow the version in a program's name, as Python's builds have it: `t` for one without its
/// global lock, then what it is built for.
const BUILDS: [&str; 8] = ["", "t", "-32", "-64", "-arm64", "t-32", "t-64", "t-arm64"];

/// The program behind an agent's connection, by the paths of executables. It helps the person at the
/// desk know who asks, and is no proof: a program can have another start it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// The one that the agent runs in, such as an MCP client. `None` where the desk cannot tell.
    pub path: Option<String>,
    /// The one that connected, where it only runs what it is given, as Node.js does.
    pub through: Option<String>,
}

impl Program {
    /// The program behind a connection. The first of `chain` is the one that connected, and each of the
    /// others is the parent of the one before. A path that the system did not give is empty.
    #[must_use]
    pub fn behind(chain: &[String]) -> Self {
        let path = chain.iter().find(|path| !is_among(&RUNNERS, path));
        let says_nothing =
            |path: &str| path.is_empty() || is_among(&STARTERS, path) || is_in_windows(path);
        Self {
            path: path.filter(|path| !says_nothing(path)).cloned(),
            through: chain
                .first()
                .filter(|path| is_among(&RUNNERS, path))
                .cloned(),
        }
    }
}

/// Whether `names` has the program at `path`. It looks for the file's name without `.exe`, first whole,
/// as for `rundll32`, then without a version, as for `python3.14t-64`.
fn is_among(names: &[&str], path: &str) -> bool {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let file = file.to_ascii_lowercase();
    let name = file.strip_suffix(".exe").unwrap_or(&file);
    let unversioned = name.split(|c: char| c.is_ascii_digit()).next();
    let unversioned = unversioned.unwrap_or(name);
    let version = name.strip_prefix(unversioned).unwrap_or_default();
    let build = version.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    names.contains(&name) || (BUILDS.contains(&build) && names.contains(&unversioned))
}

/// Whether the program at `path` is in the Windows folder of a drive. Windows' own programs start others
/// in more ways than a list can name, and no agent runs in one.
fn is_in_windows(path: &str) -> bool {
    let folder = path.split('\\').nth(1);
    folder.is_some_and(|folder| folder.eq_ignore_ascii_case("windows"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: &str = r"C:\Users\ana\AppData\Local\AnthropicClaude\claude.exe";
    const NODE: &str = r"C:\Program Files\nodejs\node.exe";
    const SHELL: &str = r"C:\Windows\System32\cmd.exe";

    fn behind(chain: &[&str]) -> Program {
        let chain: Vec<_> = chain.iter().map(|path| (*path).to_owned()).collect();
        Program::behind(&chain)
    }

    #[test]
    fn an_agent_runs_in_the_first_program_that_is_no_shell_or_interpreter() {
        let desktop = r"C:\Windows\explorer.exe";
        let program = behind(&[NODE, SHELL, NODE, SHELL, CLIENT, desktop]);
        assert_eq!(program.path.as_deref(), Some(CLIENT));
        assert_eq!(program.through.as_deref(), Some(NODE));

        let own = behind(&[CLIENT, desktop]);
        assert_eq!(own.path.as_deref(), Some(CLIENT));
        assert_eq!(own.through, None, "it connected itself");
        let named_alike = behind(&["node2mcp.exe", CLIENT]);
        assert_eq!(named_alike.path.as_deref(), Some("node2mcp.exe"));
        for python in ["/usr/bin/python3.12", "python3.14t-64.exe"] {
            let program = behind(&[python, "/opt/agent/run"]);
            assert_eq!(program.path.as_deref(), Some("/opt/agent/run"), "{python}");
        }
    }

    #[test]
    fn one_that_the_desktop_or_a_terminal_started_has_no_name() {
        for starter in ["WindowsTerminal.exe", "ConEmu64.exe"] {
            let program = behind(&[NODE, SHELL, starter, CLIENT]);
            assert_eq!(program.path, None, "{starter}");
            assert_eq!(program.through.as_deref(), Some(NODE));
        }
        assert_eq!(
            behind(&[NODE, SHELL]).path,
            None,
            "nothing says who started it"
        );
        assert_eq!(behind(&[NODE, "", CLIENT]).path, None, "nor what it is");
        assert_eq!(behind(&[]), Program::default());
    }

    #[test]
    fn a_program_in_the_windows_folder_is_not_named_whatever_it_is() {
        for own in [
            r"C:\Windows\System32\forfiles.exe",
            r"d:\WINDOWS\System32\WindowsPowerShell\v1.0\powershell_ise.exe",
        ] {
            assert_eq!(behind(&[NODE, SHELL, own, CLIENT]).path, None, "{own}");
        }
        for other in [r"C:\WindowsApps\agent.exe", r"C:\Apps\Windows\agent.exe"] {
            assert_eq!(behind(&[NODE, SHELL, other]).path.as_deref(), Some(other));
        }
    }

    #[test]
    fn each_program_on_the_lists_is_known_by_its_name() {
        for name in RUNNERS {
            let runner = format!("{name}.exe");
            let program = behind(&[&runner, CLIENT]);
            assert_eq!(program.path.as_deref(), Some(CLIENT), "{name}");
            assert_eq!(program.through, Some(runner));
        }
        for name in STARTERS {
            let program = behind(&[NODE, &format!("{name}.exe"), CLIENT]);
            assert_eq!(program.path, None, "{name}");
        }
    }
}
