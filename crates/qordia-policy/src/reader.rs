//! Reads the settings of one level of policy, each in a way that fails safe.

use qordia_core::Limit;
use qordia_manifest::{Issue, Issues};
use qordia_types::manifest_v1::Allowance;
use qordia_types::policy_settings::{Kind, MACHINE_ONLY, SETTINGS};
use semver::VersionReq;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use url::Url;

use crate::error::Level;
use crate::settings::Versions;
use crate::telemetry::{AuditDestination, web};

/// One level of policy, and where its problems go.
pub(crate) struct Reader<'a> {
    pub(crate) level: Level,
    pub(crate) map: &'a Map<String, Value>,
    pub(crate) issues: &'a mut Issues,
}

impl<'a> Reader<'a> {
    /// `AuditSinks`: as many as the runtime sends to.
    pub(crate) fn destinations(&mut self, fix: &str) -> Vec<AuditDestination> {
        let most = (
            Limit::AuditDestinations,
            "send to a collector that forwards to the rest",
        );
        self.list_of("AuditSinks", most, AuditDestination::parse, fix)
            .unwrap_or_default()
    }

    pub(crate) fn issue(&mut self, at: &str, problem: String, fix: &str) {
        let path = format!("{}: {at}", self.level);
        self.issues.push(Issue::new(path, problem, fix));
    }

    pub(crate) fn report_unknown(&mut self) {
        let map = self.map;
        let unknown = map
            .keys()
            .filter(|key| !SETTINGS.iter().any(|(name, _)| name == key));
        for key in unknown.take(Limit::ManifestIssues.max()) {
            let fix = "check its name in the ADMX file or schemas/policy.v1.json";
            self.issue(
                key,
                "Qordia has no such setting, so it is ignored".to_owned(),
                fix,
            );
        }
    }

    /// What this level sets `key` to. A setting that grants trust is the computer's alone: a
    /// user's is reported and ignored.
    pub(crate) fn get(&mut self, key: &str) -> Option<&'a Value> {
        let map = self.map;
        let value = map.get(key)?;
        if self.level == Level::User && MACHINE_ONLY.contains(&key) {
            let problem = "only the computer's policy may set it, so it is ignored".to_owned();
            self.issue(key, problem, "set it in the computer's policy");
            return None;
        }
        Some(value)
    }

    /// True or false. Left out, the opposite of `strictest`, but for one that grants, which then
    /// grants nothing.
    pub(crate) fn flag(&mut self, key: &str, strictest: bool) -> bool {
        let raw = match self.get(key) {
            None => return !strictest && !MACHINE_ONLY.contains(&key),
            Some(Value::Bool(value)) => return *value,
            Some(raw) => raw,
        };
        let counts = if strictest { "enabled" } else { "disabled" };
        let problem = format!(
            "{} is not true or false, so it counts as {counts}",
            shown(raw)
        );
        self.issue(key, problem, "set it to true or false");
        strictest
    }

    /// A list, whose entries `parse` reads. One that is not a list allows nothing, and an entry
    /// that cannot be read is left out.
    pub(crate) fn list<T>(
        &mut self,
        key: &str,
        parse: impl Fn(&str) -> Result<T, String>,
        fix: &str,
    ) -> Option<Vec<T>> {
        let most = (
            Limit::PolicyEntries,
            "shorten it, with folders in place of their files",
        );
        self.list_of(key, most, parse, fix)
    }

    /// A list as [`Self::list`] reads it, with at most the entries of `most`'s limit: those past
    /// it are left out, which `most`'s fix says how to do without.
    fn list_of<T>(
        &mut self,
        key: &str,
        (most, shorten): (Limit, &str),
        parse: impl Fn(&str) -> Result<T, String>,
        fix: &str,
    ) -> Option<Vec<T>> {
        let Value::Array(items) = self.get(key)? else {
            self.issue(
                key,
                "it is not a list, so it allows nothing".to_owned(),
                fix,
            );
            return Some(Vec::new());
        };
        let max = most.max();
        if items.len() > max {
            let problem = format!("it has over {max} entries, and those past them are left out");
            self.issue(key, problem, shorten);
        }
        let mut kept = Vec::with_capacity(items.len().min(max));
        for (i, item) in items.iter().take(max).enumerate() {
            match entry(item).and_then(&parse) {
                Ok(value) => kept.push(value),
                Err(why) => self.issue(
                    &format!("{key}[{i}]"),
                    format!("{why}, so it is left out"),
                    fix,
                ),
            }
        }
        Some(kept)
    }

    /// A number of minutes, within the schema's bounds. One that cannot be read, or is out of
    /// them, counts as 0, the strictest.
    pub(crate) fn minutes(&mut self, key: &str) -> Option<u32> {
        let raw = self.get(key)?;
        let bounds = SETTINGS.iter().find_map(|(name, kind)| match kind {
            Kind::Number { min, max } if *name == key => Some(*min..=*max),
            _ => None,
        });
        debug_assert!(bounds.is_some(), "{key} is not a number");
        let bounds = bounds.unwrap_or(0..=0);
        let minutes = raw.as_u64().and_then(|minutes| u32::try_from(minutes).ok());
        let minutes = minutes.filter(|minutes| bounds.contains(minutes));
        if minutes.is_none() {
            let (min, max) = (bounds.start(), bounds.end());
            let problem = format!(
                "{} is not a number of minutes from {min} to {max}, so it counts as 0",
                shown(raw)
            );
            self.issue(key, problem, "set it to a whole number, such as 480");
        }
        Some(minutes.unwrap_or(0))
    }

    pub(crate) fn versions(&mut self) -> Option<Versions> {
        let key = "AllowedRuntimeVersions";
        let raw = self.get(key)?;
        let range = entry(raw)
            .ok()
            .and_then(|text| VersionReq::parse(text).ok());
        if let Some(range) = range {
            return Some(Versions::Range(range));
        }
        let problem = format!(
            "{} is not a range of versions, so no version may run",
            shown(raw)
        );
        self.issue(key, problem, "give a semver range, such as >=0.4, <0.6");
        Some(Versions::Unreadable)
    }

    /// One of the values of a choice, which `values` lists. One that cannot be read counts as
    /// `strictest`, whose name comes with it.
    pub(crate) fn choice<T: DeserializeOwned>(
        &mut self,
        key: &str,
        (strictest, its_name): (T, &str),
        values: &str,
    ) -> Option<T> {
        let raw = self.get(key)?;
        if let Ok(value) = serde_json::from_value(raw.clone()) {
            return Some(value);
        }
        let problem = format!("{} is not {values}, so it counts as {its_name}", shown(raw));
        self.issue(key, problem, &format!("set it to {values}"));
        Some(strictest)
    }

    pub(crate) fn allowance(&mut self, key: &str) -> Allowance {
        self.choice(key, (Allowance::Block, "block"), "allow or block")
            .unwrap_or_default()
    }

    /// A URL the runtime posts to. One that cannot be read is left out, so nothing goes there.
    pub(crate) fn web(&mut self, key: &str) -> Option<Url> {
        let raw = self.get(key)?;
        match entry(raw).and_then(web) {
            Ok(url) => Some(url),
            Err(why) => {
                let fix = "give an https URL, such as https://otel.acme.example:4318/";
                self.issue(key, format!("{why}, so nothing is sent there"), fix);
                None
            }
        }
    }
}

/// The text of a list's entry, or of a setting that holds text.
pub(crate) fn entry(item: &Value) -> Result<&str, String> {
    let text = item
        .as_str()
        .ok_or_else(|| format!("{} is not text", shown(item)))?;
    let max = Limit::PolicyEntryBytes.max();
    Limit::PolicyEntryBytes
        .check(text.len())
        .map_err(|_| format!("it is over {max} bytes"))?;
    Ok(text)
}

/// `value` for a message, cut short.
fn shown(value: &Value) -> String {
    Limit::ErrorMessageChars.cut(&value.to_string())
}
