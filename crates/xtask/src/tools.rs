//! What the tools of agents take and answer, each as one JSON Schema with nothing to fetch, as MCP
//! follows no reference to another document.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::dacp::contexts::{complete, table};
use crate::failure::{Context, Failure, Result};
use crate::repo;

/// The generated Rust module.
pub(crate) const MODULE: &str = "tool_shapes";

/// The schema whose definitions they are.
const SOURCE: &str = "schemas/ipc/qordia/agent-tool.v1.json";

/// The other schema that they refer to.
const WINDOWS: &str = "schemas/ipc/qordia/windows.v1.json";

/// The Rust table of every definition of [`SOURCE`].
pub(crate) fn rust(root: &Path) -> Result<String> {
    let tools = repo::json(root, SOURCE)?;
    let shapes = tools.get("definitions").and_then(Value::as_object).cloned();
    let shapes = shapes.ok_or_else(|| Failure::new(format!("{SOURCE} has no definitions")))?;
    let windows = repo::json(root, WINDOWS)?;
    let docs = BTreeMap::from([(SOURCE.to_owned(), tools), (WINDOWS.to_owned(), windows)]);
    let mut schemas = BTreeMap::new();
    for (name, mut schema) in shapes {
        complete(&mut schema, SOURCE, &docs).context(&name)?;
        schemas.insert(name, schema);
    }
    let about = [
        "What the tools of agents take and answer.",
        "Each definition's name and its JSON Schema, which refers to no other, by name.",
    ];
    Ok(table(SOURCE, about, &schemas))
}
