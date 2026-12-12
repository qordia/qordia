//! Any bytes into `qordia_manifest::parse_team`: it must never panic, hang or run away with
//! memory.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Accepting or rejecting are both fine; only a crash is a finding.
    let _outcome = qordia_manifest::parse_team(data);
});
