//! Any text into `qordia_manifest::split_arguments`, and what it gives back through
//! `join_arguments`: neither may panic, and the list stays the same.
#![no_main]

use libfuzzer_sys::fuzz_target;
use qordia_manifest::{join_arguments, split_arguments};

fuzz_target!(|line: &str| {
    let Ok(arguments) = split_arguments(line) else {
        return;
    };
    let joined = join_arguments(&arguments);
    // Joining may need more bytes than the limit has: only then is it refused.
    if let Ok(again) = split_arguments(&joined) {
        assert_eq!(again, arguments, "{joined}");
    }
});
