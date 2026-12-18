//! How the runtime starts, whichever desk it opens: for a developer, with `--dev`, or only to
//! write its diagnostics, with `--diagnostics <file>`.

use std::path::PathBuf;

use qordia_policy::Policies;

use super::{StartupError, flag_value, has_flag};

const DEV_FLAG: &str = "--dev";

const DIAGNOSTICS_FLAG: &str = "--diagnostics";

/// Whether `args` start the desk for a developer: with `--dev` as an argument of its own, which
/// no link can pass, when `policies` allow dev tools.
#[must_use]
pub fn dev_flag(args: &[String], policies: &Policies) -> bool {
    policies.dev(has_flag(args, DEV_FLAG))
}

/// The file that `--diagnostics <file>` in `args` names: the zip of the runtime's diagnostics to
/// write, instead of opening a desk.
///
/// # Errors
///
/// [`StartupError::MissingValue`] when the flag names no file.
pub fn diagnostics_file(args: &[String]) -> Result<Option<PathBuf>, StartupError> {
    let file = flag_value(
        args,
        DIAGNOSTICS_FLAG,
        "the file to write the diagnostics to",
    )?;
    Ok(file.map(PathBuf::from))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup::headless_flag;

    #[test]
    fn diagnostics_are_written_to_the_file_the_flag_names() {
        let file = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|&arg| arg.to_owned()).collect();
            diagnostics_file(&args)
        };
        assert_eq!(file(&["--manifest", "q.json"]), Ok(None));
        let named = PathBuf::from("d.zip");
        assert_eq!(file(&["--diagnostics", "d.zip"]), Ok(Some(named.clone())));
        assert_eq!(file(&["--diagnostics=d.zip", "--dev"]), Ok(Some(named)));
        let missing = file(&["--diagnostics", "--manifest", "q.json"]).unwrap_err();
        assert_eq!(
            missing.to_string(),
            "`--diagnostics` needs the file to write the diagnostics to"
        );
    }

    fn policies(machine: Option<serde_json::Value>) -> Policies {
        let read = qordia_policy::Read {
            machine,
            user: None,
        };
        Policies::parse(&read).unwrap()
    }

    #[test]
    fn only_an_argument_of_its_own_starts_a_desk_for_a_developer() {
        let unmanaged = policies(None);
        let dev = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|&a| a.to_owned()).collect();
            dev_flag(&args, &unmanaged)
        };
        assert!(dev(&["--manifest", "qordia.json", "--dev"]));
        assert!(!dev(&["--manifest", "qordia.json"]));
        assert!(!dev(&[
            "qordia://launch?manifest=https://acme.example/q.json&--dev"
        ]));
        assert!(!dev(&["--dev=true"]));
        let headless = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|&a| a.to_owned()).collect();
            headless_flag(&args)
        };
        assert!(headless(&["--headless", "--manifest", "qordia.json"]));
        assert!(!headless(&[
            "qordia://launch?manifest=https://acme.example/q.json&--headless"
        ]));
    }

    #[test]
    fn policy_can_turn_dev_tools_off() {
        let off = policies(Some(serde_json::json!({"DevToolsEnabled": false})));
        assert!(!dev_flag(&["--dev".to_owned()], &off));
    }
}
