//! What the parse tests share: a desk's location, and manifests built around a few fields.

use qordia_manifest::{Issue, parse};
use serde_json::Value;
use url::Url;

pub(crate) fn local() -> Url {
    Url::parse("file:///C:/desk/qordia.json").unwrap()
}

/// A manifest with `apps`, `platform` fields after `id` and `name`, and top-level fields
/// after `apps`. Each of the extras starts with a comma.
pub(crate) fn manifest(apps: &str, platform: &str, top: &str) -> String {
    format!(r#"{{"platform": {{"id": "acme", "name": "Acme"{platform}}}, "apps": [{apps}]{top}}}"#)
}

pub(crate) fn issues(text: &str) -> Vec<Issue> {
    parse(text.as_bytes(), &local())
        .unwrap_err()
        .issues()
        .to_vec()
}

/// The path and the problem of each issue of `desk` once `change` has changed it.
pub(crate) fn problems(mut desk: Value, change: impl FnOnce(&mut Value)) -> Vec<(String, String)> {
    change(&mut desk);
    let found = issues(&desk.to_string()).into_iter();
    found.map(|issue| (issue.path, issue.problem)).collect()
}

pub(crate) const BLOTTER: &str = r#"{"appId": "blotter", "title": "Blotter", "type": "web", "details": {"url": "blotter/index.html"}}"#;
