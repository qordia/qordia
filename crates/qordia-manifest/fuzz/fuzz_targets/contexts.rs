//! Any entries of `native.contexts` with any value: filling them may not panic, and gives one argument
//! for each entry, which programs split back into the same list.
#![no_main]

use libfuzzer_sys::fuzz_target;
use qordia_manifest::{AppSource, join_arguments, parse, split_arguments};
use serde_json::{Value, json};
use url::Url;

fuzz_target!(|given: (Vec<String>, &str)| {
    let (mut entries, value) = given;
    entries.extend(["{a}".to_owned(), "--a={a}".to_owned()]);
    let app = json!({
        "appId": "a", "title": "A", "type": "native",
        "details": { "path": "a.exe", "arguments": "/x" },
        "native": { "contexts": { "t": entries } },
    });
    let desk = json!({ "platform": { "id": "a", "name": "A" }, "apps": [app] });
    let at = Url::parse("file:///C:/desk/qordia.json").unwrap();
    let desk = match parse(desk.to_string().as_bytes(), &at) {
        Ok(desk) => desk,
        Err(error) => {
            let of_entries = |path: &str| path.starts_with("apps[0].native.contexts");
            assert!(error.issues().iter().all(|it| of_entries(&it.path)), "{error}");
            return;
        }
    };
    let AppSource::Native(native) = &desk.apps()[0].source else {
        unreachable!("it is a native app");
    };
    let Value::Object(context) = json!({ "type": "t", "a": value }) else {
        unreachable!("it is an object");
    };
    let Ok(started) = native.given(&context) else {
        return;
    };
    assert_eq!(started.arguments.len(), entries.len() + 1);
    let line = join_arguments(&started.arguments);
    assert_eq!(split_arguments(&line).as_ref(), Ok(&started.arguments), "{line}");
});
