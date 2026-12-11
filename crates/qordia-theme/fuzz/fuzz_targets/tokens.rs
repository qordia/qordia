//! Any JSON into `TokenTree::parse`, then resolved over the default theme: it must never panic,
//! hang or run away with memory.
#![no_main]

use libfuzzer_sys::fuzz_target;
use qordia_theme::{Layers, Mode, SystemLook, TokenTree, default_theme, resolve};

fuzz_target!(|data: &[u8]| {
    let Ok(document) = serde_json::from_slice::<serde_json::Value>(data) else {
        return;
    };
    let (Ok(tree), Ok(default)) = (TokenTree::parse(&document, "fuzz"), default_theme()) else {
        return;
    };
    let layers = Layers { default: &default, package: None, desk: Some(&tree), team: None };
    // Accepting or rejecting are both fine; only a crash is a finding.
    let _outcome = resolve(&layers, Mode::Light, &SystemLook::default());
});
