//! The desk's string packages: where each comes from.

use qordia_core::Limit;
use qordia_types::manifest_v1::StringPackage;

use crate::check::within;
use crate::error::Issues;
use crate::location::Base;
use crate::model::ModuleSource;
use crate::theme::data_package;

/// Where each of the string packages `records` lists comes from, resolved against `base`, in their
/// order; one that cannot be found is left out with the problem in `issues`.
pub(crate) fn strings(
    records: &[StringPackage],
    base: &Base,
    issues: &mut Issues,
) -> Vec<ModuleSource> {
    let fix = format!(
        "list at most {} string packages",
        Limit::StringPackages.max()
    );
    if !within(
        "strings",
        records.len(),
        Limit::StringPackages,
        &fix,
        issues,
    ) {
        return Vec::new();
    }
    let listed = records.iter().enumerate().filter_map(|(index, record)| {
        let at = |field: &str| format!("strings[{index}].{field}");
        let integrity = record.integrity.as_deref();
        let source = data_package(&record.source, integrity, at, base, "string package");
        issues.keep(source)
    });
    listed.collect()
}
