use qordia_policy::{Level, Policies};
use serde_json::{Value, json};

use crate::support::{levels, machine, refusal};

const RISK: &str = r"C:\Program Files\Acme\Risk\risk.exe";
const ACME: Option<&str> = Some("Acme Ltd");

/// Which setting stops the program at `path` that `publisher` signed on a desk, `local` or not.
fn stopped(
    policies: &Policies,
    local: bool,
    (path, publisher): (&str, Option<&str>),
) -> Option<(Level, &'static str)> {
    let rules = policies.native_apps(local);
    let checked = rules.check(path, || publisher.map(str::to_owned));
    if rules.check_desk().is_err() {
        assert_eq!(checked, rules.check_desk());
    }
    checked.is_err().then(|| {
        let refused = refusal(checked);
        (refused.level, refused.key)
    })
}

fn list(entries: &[&str]) -> Value {
    json!({ "AllowedNativeApps": entries })
}

#[test]
fn a_desk_on_this_computer_starts_what_its_manifest_lists() {
    for policies in [levels(None, None), machine(json!({}))] {
        assert_eq!(stopped(&policies, true, (RISK, None)), None);
    }
    let off = levels(None, Some(json!({ "NativeAppsEnabled": false })));
    let by = Some((Level::User, "NativeAppsEnabled"));
    assert_eq!(stopped(&off, true, (RISK, None)), by);
    let unreadable = machine(json!({ "NativeAppsEnabled": "yes" }));
    let by = Some((Level::Machine, "NativeAppsEnabled"));
    assert_eq!(stopped(&unreadable, true, (RISK, None)), by);
}

#[test]
fn a_desk_from_the_network_needs_the_computers_policy() {
    let desks = json!(["https://desks.acme.example/"]);
    let program = (RISK, ACME);
    let by = |key| Some((Level::Machine, key));
    for policies in [
        levels(None, None),
        machine(json!({ "AllowedManifestUrls": desks })),
        levels(None, Some(list(&[RISK]))),
    ] {
        assert_eq!(stopped(&policies, false, program), by("AllowedNativeApps"));
    }
    let listed = levels(
        Some(list(&[RISK])),
        Some(json!({ "AllowedManifestUrls": desks })),
    );
    assert_eq!(stopped(&listed, false, program), by("AllowedManifestUrls"));
    assert_eq!(stopped(&listed, true, program), None);
    for vouches in [
        json!({ "AllowedNativeApps": [RISK], "AllowedManifestUrls": desks }),
        json!({ "AllowedNativeApps": [RISK], "RequireSignedManifest": true }),
    ] {
        let policies = machine(vouches);
        assert_eq!(stopped(&policies, false, program), None);
        let other = (r"C:\Tools\other.exe", None);
        assert_eq!(stopped(&policies, false, other), by("AllowedNativeApps"));
    }
}

#[test]
fn a_program_is_allowed_by_its_path_its_folder_or_its_publisher() {
    let folder = r"c:\program files\ACME\";
    for (entry, program, allowed) in [
        (RISK, (RISK, None), true),
        (r"c:\PROGRAM files\acme\risk\RISK.EXE", (RISK, None), true),
        (
            RISK,
            (r"C:\Program Files\Acme\Risk\risk.exe.exe", None),
            false,
        ),
        (folder, (RISK, None), true),
        (
            folder,
            (r"C:\Program Files\Acme Tools\risk.exe", None),
            false,
        ),
        (r"C:\", (RISK, None), true),
        (r"D:\", (RISK, None), false),
        ("publisher:Acme Ltd", (RISK, ACME), true),
        (" publisher: Acme Ltd ", (RISK, ACME), true),
        ("publisher:Acme", (RISK, ACME), false),
        ("publisher:acme ltd", (RISK, ACME), false),
        ("publisher:Acme Ltd", (RISK, None), false),
    ] {
        let policies = machine(list(&[entry]));
        assert_eq!(policies.issues(), [], "{entry}");
        let stopped = stopped(&policies, true, program);
        assert_eq!(stopped.is_none(), allowed, "{entry} and {program:?}");
    }
}

#[test]
fn every_level_with_a_list_must_allow_a_program() {
    let both = levels(
        Some(list(&[r"C:\Program Files\"])),
        Some(list(&["publisher:Acme Ltd"])),
    );
    assert_eq!(stopped(&both, true, (RISK, ACME)), None);
    let by = |level| Some((level, "AllowedNativeApps"));
    assert_eq!(stopped(&both, true, (RISK, None)), by(Level::User));
    let elsewhere = (r"C:\Tools\risk.exe", ACME);
    assert_eq!(stopped(&both, true, elsewhere), by(Level::Machine));
}

#[test]
fn the_publisher_is_wanted_only_where_it_decides() {
    let wants = |policies: Policies| {
        let mut asked = false;
        let rules = policies.native_apps(true);
        let _allowed = rules.check(RISK, || {
            asked = true;
            None
        });
        asked
    };
    let publisher = "publisher:Acme Ltd";
    assert!(!wants(levels(None, None)));
    assert!(!wants(machine(list(&[RISK]))));
    assert!(!wants(machine(list(&[publisher, RISK]))));
    assert!(wants(machine(list(&[publisher]))));
    assert!(wants(levels(Some(list(&[publisher])), Some(list(&[RISK])))));
}

#[test]
fn a_refusal_says_who_signed_the_program_where_that_counts() {
    let problem = |policies: Policies, publisher: Option<&str>| {
        let rules = policies.native_apps(true);
        refusal(rules.check(RISK, || publisher.map(str::to_owned))).problem
    };
    let (elsewhere, acme) = (list(&[r"C:\Tools\"]), list(&["publisher:Acme Ltd"]));
    let both = levels(Some(acme.clone()), Some(elsewhere.clone()));
    for by_path in [problem(machine(elsewhere), None), problem(both, ACME)] {
        assert!(by_path.ends_with("risk.exe"), "{by_path}");
    }
    let unsigned = problem(machine(acme.clone()), None);
    assert!(unsigned.contains("no valid signature"), "{unsigned}");
    let other = problem(machine(acme), Some("Acme GmbH"));
    assert!(other.contains("signed by Acme GmbH"), "{other}");
}

#[test]
fn an_entry_that_cannot_be_read_allows_nothing() {
    for entry in [
        "",
        "publisher:",
        "risk.exe",
        r"C:\Program Files\Acme",
        r"%ProgramFiles%\Acme\",
        r"\\server\tools\",
        r"C:\Tools\..\",
        r"C:\Tools\\",
        r"C:\Windows\System32\cmd.exe",
        "C:/Tools/risk.exe",
    ] {
        let policies = machine(list(&[entry]));
        let [issue] = policies.issues() else {
            panic!("{entry}: {:?}", policies.issues());
        };
        assert_eq!(
            issue.path, "machine policy: AllowedNativeApps[0]",
            "{entry}"
        );
        assert!(stopped(&policies, true, (RISK, ACME)).is_some(), "{entry}");
    }
}
