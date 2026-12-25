//! What an agent wrote, as an approval shows it: short, and with nothing in it that people do not
//! see.

use std::borrow::Cow;

use qordia_core::Limit;
use qordia_manifest::is_unseen;
use serde_json::{Map, Value};

/// `text` on one line of at most [`Limit::ApprovalTextChars`], and `…` where it goes on. A character
/// that people do not see becomes `�`, as the order of the text or a part of it could hide in it.
#[must_use]
pub fn quoted(text: &str) -> String {
    let max = Limit::ApprovalTextChars.max();
    let mut shown: String = text.chars().take(max).map(seen).collect();
    if text.chars().nth(max).is_some() {
        shown.push('…');
    }
    shown
}

/// The same for a path, which says most at its end: where it is longer, `…` stands for its start.
#[must_use]
pub fn quoted_end(path: &str) -> String {
    let over = path
        .chars()
        .count()
        .saturating_sub(Limit::ApprovalTextChars.max());
    let end: String = path.chars().skip(over).map(seen).collect();
    if over > 0 { format!("…{end}") } else { end }
}

const fn seen(c: char) -> char {
    match c {
        '\n' | '\r' | '\t' => ' ',
        c if c.is_control() || is_unseen(c) => char::REPLACEMENT_CHARACTER,
        c => c,
    }
}

/// The first [`Limit::ApprovalFields`] values in `context`, each [`quoted`] and named by its path,
/// such as `id.ticker`, and how many more there are. FDC3's `name` and `id` go first, as they say
/// which thing it is, so that no other name takes their place. Its type is not among them. The
/// `metadata` that goes to other apps with it comes last.
#[must_use]
pub fn fields(
    context: &Map<String, Value>,
    metadata: Option<&Value>,
) -> (Vec<(String, String)>, usize) {
    listed(context.iter().filter(|(name, _)| *name != "type"), metadata)
}

/// The same for what an agent gives a tool of an MCP server, whose `type` is a value like any other.
#[must_use]
pub fn arguments(given: &Map<String, Value>) -> (Vec<(String, String)>, usize) {
    listed(given.iter(), None)
}

fn listed<'a>(
    given: impl Iterator<Item = (&'a String, &'a Value)>,
    metadata: Option<&'a Value>,
) -> (Vec<(String, String)>, usize) {
    let mut first: Vec<_> = given.collect();
    first.sort_by_key(|(name, _)| match name.as_str() {
        "name" => 0,
        "id" => 1,
        _ => 2,
    });
    let first = first.into_iter().map(|(name, value)| (name.into(), value));
    let metadata = metadata.filter(|it| it.as_object().is_none_or(|it| !it.is_empty()));
    let last = metadata.map(|it| ("metadata".into(), it));
    let all: Named<'_> = Box::new(first.chain(last));
    let (mut shown, mut more) = (Vec::new(), 0);
    // What is left at each level, and the path of that level. A path is made only for a value that
    // shows, as an agent may send long names over many values.
    let mut left = vec![(String::new(), all)];
    while let Some((path, values)) = left.last_mut() {
        let Some((name, value)) = values.next() else {
            left.pop();
            continue;
        };
        let room = shown.len() < Limit::ApprovalFields.max();
        let path = if room {
            within(path, &name)
        } else {
            String::new()
        };
        match held(value) {
            Some(inside) => left.push((path, inside)),
            None if !room => more += 1,
            None => shown.push((quoted(&path), quoted_value(value))),
        }
    }
    (shown, more)
}

/// Values, each with its name.
type Named<'a> = Box<dyn Iterator<Item = (Cow<'a, str>, &'a Value)> + 'a>;

/// The values that `value` holds. `None` for one that holds none, whose name may still say something.
fn held(value: &Value) -> Option<Named<'_>> {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            Some(Box::new(fields.iter().map(|(name, it)| (name.into(), it))))
        }
        Value::Array(items) if !items.is_empty() => {
            let items = items.iter().enumerate();
            Some(Box::new(items.map(|(at, it)| (at.to_string().into(), it))))
        }
        _ => None,
    }
}

/// The path of `name` within `path`, as far as [`quoted`] shows one.
fn within(path: &str, name: &str) -> String {
    let dot = if path.is_empty() { "" } else { "." };
    let whole = [path, dot, name].into_iter().flat_map(str::chars);
    whole.take(Limit::ApprovalTextChars.max() + 1).collect()
}

fn quoted_value(value: &Value) -> String {
    match value {
        Value::String(text) => quoted(text),
        other => quoted(&other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn shown(context: &Value) -> (Vec<(String, String)>, usize) {
        fields(context.as_object().unwrap(), Some(&json!({})))
    }

    #[test]
    fn a_text_is_cut_and_shows_what_people_do_not_see() {
        let max = Limit::ApprovalTextChars.max();
        assert_eq!(quoted(&"é".repeat(max)), "é".repeat(max));
        assert_eq!(quoted(&"é".repeat(max + 1)), "é".repeat(max) + "…");
        assert_eq!(quoted("two\nlines"), "two lines");
        for unseen in ['\u{202e}', '\u{200b}', '\u{1b}', '\u{e0041}'] {
            assert_eq!(quoted(&format!("a{unseen}b")), "a\u{fffd}b");
        }
    }

    #[test]
    fn a_context_shows_its_first_fields_and_counts_the_rest() {
        let instrument = json!({
            "type": "fdc3.instrument",
            "a": 1,
            "id": { "ticker": "AAPL", "type": "x" },
            "name": "Apple",
            "sizes": [100],
        });
        let listed = [
            ("name", "Apple"),
            ("id.ticker", "AAPL"),
            ("id.type", "x"),
            ("a", "1"),
            ("sizes.0", "100"),
        ];
        let listed = listed.map(|(name, value)| (name.to_owned(), value.to_owned()));
        assert_eq!(shown(&instrument), (listed.to_vec(), 0));
        let max = Limit::ApprovalFields.max();
        let of = |count| Value::Object((0..count).map(|n| (n.to_string(), json!(n))).collect());
        let (all, more) = shown(&of(max));
        assert_eq!((all.len(), more), (max, 0));
        let (cut, more) = shown(&of(max + 3));
        assert_eq!((cut.len(), more), (max, 3));
    }

    #[test]
    fn nothing_that_goes_to_other_apps_is_left_out() {
        let context = json!({ "type": "t", "empty": {}, "none": [] });
        let metadata = json!({ "custom": { "note": "Sell" } });
        let (listed, more) = fields(context.as_object().unwrap(), Some(&metadata));
        let listed: Vec<_> = listed
            .iter()
            .map(|(n, v)| (n.as_str(), v.as_str()))
            .collect();
        assert_eq!(
            listed,
            [
                ("empty", "{}"),
                ("none", "[]"),
                ("metadata.custom.note", "Sell")
            ]
        );
        assert_eq!(more, 0);
    }

    #[test]
    fn what_a_tool_outside_gets_shows_whole() {
        let given = json!({ "type": "delete", "repo": "desk" });
        let shown = arguments(given.as_object().unwrap());
        let listed = [("repo", "desk"), ("type", "delete")];
        let listed = listed.map(|(name, value)| (name.to_owned(), value.to_owned()));
        assert_eq!(shown, (listed.to_vec(), 0));
    }

    #[test]
    fn a_long_name_over_many_values_is_cut() {
        let max = Limit::ApprovalTextChars.max();
        let name = "n".repeat(max * 2);
        let context = json!({ name.clone(): { name.clone(): vec![0; 100] } });
        let (listed, more) = shown(&context);
        let cut = format!("{}…", &name[..max]);
        let all = vec![(cut, "0".to_owned()); Limit::ApprovalFields.max()];
        assert_eq!((listed, more), (all, 100 - Limit::ApprovalFields.max()));
    }
}
