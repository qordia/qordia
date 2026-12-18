//! `runtime.version`: the runtime the desk is made for.

use qordia_manifest::parse;

use crate::support::{BLOTTER, issues, local, manifest};

#[test]
fn a_desk_may_name_its_runtimes_version_exactly() {
    let named = manifest(BLOTTER, "", r#", "runtime": {"version": "0.4.2"}"#);
    let parsed = parse(named.as_bytes(), &local()).unwrap();
    let version = parsed.runtime_version().map(ToString::to_string);
    assert_eq!(version.as_deref(), Some("0.4.2"));
    let unnamed = parse(manifest(BLOTTER, "", "").as_bytes(), &local()).unwrap();
    assert_eq!(unnamed.runtime_version(), None);
    for version in ["^0.4.2", "0.4", "v0.4.2", "latest"] {
        let found = issues(&manifest(
            BLOTTER,
            "",
            &format!(r#", "runtime": {{"version": "{version}"}}"#),
        ));
        assert_eq!(found[0].path, "runtime.version", "{version}");
        assert!(
            found[0].fix.contains("qordia --version"),
            "{}",
            found[0].fix
        );
    }
}
