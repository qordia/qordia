//! Any bytes as the default theme's resolver document, loaded and checked: it must never panic,
//! hang or run away with memory.
#![no_main]

use libfuzzer_sys::fuzz_target;
use qordia_theme::{ThemeFile, check, default_files, load};

fuzz_target!(|data: &[u8]| {
    let mut theme = default_files();
    let Ok(resolver) = ThemeFile::parse("default.resolver.json") else {
        return;
    };
    theme.insert(resolver, data);
    // Accepting or rejecting are both fine; only a crash is a finding.
    if let Ok(package) = load(&theme) {
        let _report = check(&package);
    }
});
