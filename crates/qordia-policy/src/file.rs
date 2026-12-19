//! Machine policy as a file holds it.

use qordia_manifest::Issue;
use serde_json::{Map, Value};

use crate::{Level, Policies, PolicyError, Read};

/// Machine policy as a file holds it, such as `policy/policy.json`, checked as the runtime reads
/// it: its settings, and what policy cannot read in them. `qordia validate --policy` reports those,
/// and the MSI's `POLICYFILE` is refused for them.
///
/// # Errors
///
/// [`PolicyError::Unreadable`] when `value` is not a JSON object.
pub fn machine_file(value: Value) -> Result<(Map<String, Value>, Vec<Issue>), PolicyError> {
    let read = Read {
        machine: Some(value),
        user: None,
    };
    let issues = Policies::parse(&read)?.issues().to_vec();
    match read.machine {
        Some(Value::Object(settings)) => Ok((settings, issues)),
        // Parsing refuses anything else.
        _ => Err(PolicyError::Unreadable {
            level: Level::Machine,
            reason: "it is not a JSON object".to_owned(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_file_gives_its_settings_and_what_policy_cannot_read_in_them() {
        let (settings, issues) = machine_file(json!({"DevToolsEnabled": false})).unwrap();
        assert_eq!(settings["DevToolsEnabled"], json!(false));
        assert_eq!(issues, []);
        let (_, issues) = machine_file(json!({"OfflineGraceMinutes": "soon"})).unwrap();
        assert!(issues[0].path.contains("OfflineGraceMinutes"), "{issues:?}");
        assert!(matches!(
            machine_file(json!([])),
            Err(PolicyError::Unreadable { .. })
        ));
    }
}
