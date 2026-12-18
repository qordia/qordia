//! A file of machine policy, as `qordia validate --policy` checks it: read as the runtime reads the
//! computer's policy, with what is wrong with it and what each setting it sets does.

use qordia_core::Limit;
use qordia_policy::{Policies, Read};
use qordia_types::policy_settings::DESCRIPTIONS;
use serde::Serialize;
use serde_json::Value;

use crate::desk::Found;

/// What a file of policy sets.
#[derive(Debug, Serialize)]
pub(crate) struct Policy {
    /// Each problem, at the setting it is in.
    issues: Vec<Found>,
    /// Each setting it sets that Qordia knows, in the schema's order.
    settings: Vec<Setting>,
}

/// A setting, and what it does.
#[derive(Debug, Serialize)]
struct Setting {
    name: &'static str,
    description: &'static str,
}

/// The policy `bytes`, as the computer's.
pub(crate) fn policy(bytes: &[u8]) -> Policy {
    if Limit::PolicyBytes.check(bytes.len()).is_err() {
        let most = Limit::PolicyBytes.max();
        return unreadable(&format!(
            "it is over {most} bytes, which the runtime reads at most"
        ));
    }
    let value: Value = match serde_json::from_slice(bytes) {
        Ok(value) => value,
        Err(error) => return unreadable(&format!("it is not JSON: {error}")),
    };
    let settings = DESCRIPTIONS
        .iter()
        .filter(|(name, _)| value.get(name).is_some())
        .map(|&(name, description)| Setting { name, description })
        .collect();
    let read = Read {
        machine: Some(value),
        user: None,
    };
    let policies = match Policies::parse(&read) {
        Ok(policies) => policies,
        Err(error) => return unreadable(&error.to_string()),
    };
    let issues = policies.issues().iter().map(|issue| {
        // Each is at a setting of a level, such as `machine policy: CustomCAs`.
        let at = issue
            .path
            .split_once(": ")
            .map_or(&*issue.path, |(_, at)| at);
        Found::new(at, &issue.problem, &issue.fix)
    });
    Policy {
        issues: issues.collect(),
        settings,
    }
}

fn unreadable(problem: &str) -> Policy {
    let fix = "write the policy as a JSON object of settings, as policy/policy.json shows";
    Policy {
        issues: vec![Found::new(".", problem, fix)],
        settings: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::tests::strings;

    fn read(policy: &str) -> Value {
        serde_json::to_value(super::policy(policy.as_bytes())).unwrap()
    }

    #[test]
    fn a_policy_says_what_each_of_its_settings_does() {
        let checked = read(r#"{ "DevToolsEnabled": false, "BridgeEnabled": true }"#);
        assert_eq!(checked["issues"], json!([]));
        let names = strings(&checked["settings"], "name");
        assert_eq!(names, ["BridgeEnabled", "DevToolsEnabled"]);
        assert!(
            checked["settings"][0]["description"]
                .as_str()
                .unwrap()
                .len()
                > 20
        );
    }

    #[test]
    fn a_policy_with_problems_says_which_setting_has_each() {
        let checked = read(r#"{ "DevToolsEnabld": false, "OfflineGraceMinutes": -1 }"#);
        let paths = strings(&checked["issues"], "path");
        assert!(paths.contains(&"DevToolsEnabld"), "{paths:?}");
        assert!(paths.contains(&"OfflineGraceMinutes"), "{paths:?}");
        assert_eq!(read("[]")["issues"][0]["path"], ".");
        assert_eq!(read("{")["issues"][0]["path"], ".");
    }
}
