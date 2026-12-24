//! The program behind an agent's connection, as far as the desk can tell.

/// What runs other programs and says nothing of who had it do so: shells and interpreters.
const RUNNERS: [&str; 33] = [
    "bash",
    "bun",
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
    "pythonw",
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
const STARTERS: [&str; 18] = [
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
    "wezterm",
    "wezterm-gui",
    "windowsterminal",
    "wininit",
];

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
    /// others is the parent of the one before.
    #[must_use]
    pub fn behind(chain: &[String]) -> Self {
        let is = |names: &[&str], path: &str| names.contains(&name(path).as_str());
        let path = chain.iter().find(|path| !is(&RUNNERS, path));
        Self {
            path: path.filter(|path| !is(&STARTERS, path)).cloned(),
            through: chain.first().filter(|path| is(&RUNNERS, path)).cloned(),
        }
    }
}

/// The name of the program at `path`, without its extension and the version that Python's have.
fn name(path: &str) -> String {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let file = file.to_ascii_lowercase();
    let name = file.strip_suffix(".exe").unwrap_or(&file);
    let version = |c: char| c.is_ascii_digit() || c == '.';
    name.trim_end_matches(version).to_owned()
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
        let python = behind(&["/usr/bin/python3.12", "/opt/agent/run"]);
        assert_eq!(python.path.as_deref(), Some("/opt/agent/run"));
    }

    #[test]
    fn one_that_the_desktop_or_a_terminal_started_has_no_name() {
        for starter in [
            "explorer.exe",
            "WindowsTerminal.exe",
            "ConEmu64.exe",
            "svchost.exe",
        ] {
            let program = behind(&[NODE, SHELL, starter, CLIENT]);
            assert_eq!(program.path, None, "{starter}");
            assert_eq!(program.through.as_deref(), Some(NODE));
        }
        assert_eq!(
            behind(&[NODE, SHELL]).path,
            None,
            "nothing says who started it"
        );
        assert_eq!(behind(&[]), Program::default());
    }
}
