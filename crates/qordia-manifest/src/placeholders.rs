//! The arguments of a native app that hold values of a context, such as `{id.ticker}`. A context comes
//! from another app, so what is in it may fill an argument and never add one, or turn one into an option.

use core::iter::Peekable;
use core::str::Chars;

use qordia_core::Limit;
use serde_json::{Map, Value};

/// Why an entry with placeholders cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum TemplateError {
    /// A `{` or `}` that is part of no placeholder.
    #[error("it has a `{{` or a `}}` that is part of no placeholder")]
    Brace,
    /// A placeholder that names no value.
    #[error("it has a placeholder that names no value")]
    Name,
    /// A control character.
    #[error("it has a control character, such as a line break")]
    Control,
}

/// Why a context cannot be given to a native app as arguments. It never tells what is in the context.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unfilled {
    /// A value cannot fill the entry it is for.
    #[error("the context cannot fill `{entry}`: {why}")]
    Value {
        /// The entry, as the manifest has it.
        entry: String,
        /// The rule it breaks.
        why: ValueRefusal,
    },
    /// There are too many arguments, or too long ones, with those from the context.
    #[error("the arguments are past a limit once the context fills them")]
    TooMuch,
    /// The app takes no context of this type.
    #[error("the app takes no context of this type as arguments")]
    Type,
}

/// Why a value cannot fill a placeholder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ValueRefusal {
    /// There is none, or none that is text or a number.
    #[error("it has no text or number there")]
    Missing,
    /// It is longer than [`Limit::NativeValueBytes`].
    #[error("the value is longer than {} bytes", Limit::NativeValueBytes.max())]
    TooLong,
    /// It has a character that could end an argument.
    #[error("the value has a character that no argument may take from a context")]
    Character,
    /// It would make the argument an option.
    #[error(
        "the value would start the argument with `-`, `/` or `@`, which programs read as an option"
    )]
    Option,
}

/// One argument, with placeholders for values of a context.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    /// As the manifest has it.
    pub(crate) entry: String,
    parts: Vec<Part>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    /// The value under these names, each in the one before.
    Value(Vec<String>),
}

impl Template {
    /// Reads `entry`: text with `{name.name}` for a value, and `{{` or `}}` for a brace.
    pub(crate) fn read(entry: &str) -> Result<Self, TemplateError> {
        if entry.contains(char::is_control) {
            return Err(TemplateError::Control);
        }
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut rest = entry.chars().peekable();
        while let Some(c) = rest.next() {
            match c {
                '{' | '}' if rest.next_if_eq(&c).is_some() => text.push(c),
                '{' => {
                    parts.push(Part::Text(core::mem::take(&mut text)));
                    parts.push(Part::Value(names(&mut rest)?));
                }
                '}' => return Err(TemplateError::Brace),
                _ => text.push(c),
            }
        }
        parts.push(Part::Text(text));
        let entry = entry.to_owned();
        Ok(Self { entry, parts })
    }

    /// Whether it has a placeholder.
    pub(crate) fn has_values(&self) -> bool {
        self.parts.iter().any(|it| matches!(it, Part::Value(_)))
    }

    /// The argument, with the values of `context` in it.
    pub(crate) fn fill(&self, context: &Map<String, Value>) -> Result<String, Unfilled> {
        let mut argument = String::new();
        for part in &self.parts {
            match part {
                Part::Text(text) => argument.push_str(text),
                Part::Value(names) => {
                    let value = value(context, names, argument.trim().is_empty());
                    let value = value.map_err(|why| Unfilled::Value {
                        entry: self.entry.clone(),
                        why,
                    });
                    argument.push_str(&value?);
                }
            }
            let length = Limit::NativeArgumentsBytes.check(argument.len());
            length.map_err(|_| Unfilled::TooMuch)?;
        }
        Ok(argument)
    }
}

/// The names in a placeholder whose `{` has been read, and its `}`.
fn names(rest: &mut Peekable<Chars<'_>>) -> Result<Vec<String>, TemplateError> {
    let mut path = String::new();
    loop {
        match rest.next() {
            Some('}') => break,
            None | Some('{') => return Err(TemplateError::Brace),
            Some(c) => path.push(c),
        }
    }
    let names: Vec<String> = path.split('.').map(str::to_owned).collect();
    if names.iter().any(String::is_empty) {
        return Err(TemplateError::Name);
    }
    Ok(names)
}

/// The text of what `context` has under `names`, if it may fill an argument, which it would start if
/// it is `first`.
fn value(
    context: &Map<String, Value>,
    names: &[String],
    first: bool,
) -> Result<String, ValueRefusal> {
    let mut names = names.iter();
    let found = names.next().and_then(|name| context.get(name));
    let found = found.and_then(|found| names.try_fold(found, |within, name| within.get(name)));
    let text = match found {
        Some(Value::String(text)) if !text.trim().is_empty() => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        _ => return Err(ValueRefusal::Missing),
    };
    let length = Limit::NativeValueBytes.check(text.len());
    length.map_err(|_| ValueRefusal::TooLong)?;
    if text.contains(|c: char| c == '"' || c.is_control() || turns(c)) {
        return Err(ValueRefusal::Character);
    }
    if first && text.trim_start().starts_with(['-', '/', '@']) {
        return Err(ValueRefusal::Option);
    }
    Ok(text)
}

/// The characters that Windows turns into a control character or one of `"`, `\`, `-`, `/` and `@` for a
/// program that reads its arguments in an ANSI code page, in hexadecimal. It does so before the program
/// splits them, so there such a character ends an argument or starts an option. A test of
/// `qordia-sys-windows` compares the list with Windows.
const ANSI: &str = include_str!("ansi.txt");

/// Whether [`ANSI`] lists `c`.
fn turns(c: char) -> bool {
    let is = |line| u32::from_str_radix(line, 16) == Ok(u32::from(c));
    !c.is_ascii() && ANSI.lines().any(is)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    fn fill(entry: &str, context: &Value) -> Result<String, ValueRefusal> {
        let filled = Template::read(entry).unwrap();
        let filled = filled.fill(context.as_object().unwrap());
        filled.map_err(|error| match error {
            Unfilled::Value { entry: named, why } => {
                assert_eq!(named, entry);
                why
            }
            other => panic!("{other}"),
        })
    }

    #[test]
    fn a_placeholder_is_the_text_or_number_under_its_names() {
        let context = json!({
            "name": "Apple Inc", "id": {"ticker": "AAPL", "a b-c": "x"}, "size": 1.5, "{id}": "no",
        });
        for (entry, argument) in [
            ("/symbol", "/symbol"),
            ("", ""),
            ("{id.ticker}", "AAPL"),
            ("--for={name}/{id.ticker}", "--for=Apple Inc/AAPL"),
            ("{id.a b-c}", "x"),
            ("{size}", "1.5"),
            ("{{{id.ticker}}}", "{AAPL}"),
            ("{{id.ticker}}", "{id.ticker}"),
        ] {
            assert_eq!(fill(entry, &context).as_deref(), Ok(argument), "{entry}");
        }
    }

    #[test]
    fn a_value_is_never_read_for_placeholders() {
        let context = json!({"a": "{b}", "b": "x"});
        assert_eq!(fill("{a}", &context).as_deref(), Ok("{b}"));
    }

    #[test]
    fn an_entry_that_nobody_meant_is_refused() {
        for (entry, error) in [
            ("{id.ticker", TemplateError::Brace),
            ("id}", TemplateError::Brace),
            ("{a{b}}", TemplateError::Brace),
            ("{}", TemplateError::Name),
            ("{id.}", TemplateError::Name),
            ("{.id}", TemplateError::Name),
            ("a\nb", TemplateError::Control),
            ("{a\tb}", TemplateError::Control),
        ] {
            assert_eq!(Template::read(entry), Err(error), "{entry}");
        }
    }

    #[test]
    fn a_value_that_is_not_there_or_is_no_text_is_refused() {
        let context = json!({
            "yes": true, "none": null, "list": ["a"], "id": {"ticker": "A"}, "blank": " ", "empty": "",
        });
        for entry in [
            "{yes}",
            "{none}",
            "{list}",
            "{list.0}",
            "{id}",
            "{id.isin}",
            "{id.ticker.x}",
            "{blank}",
            "{empty}",
            "{other}",
        ] {
            assert_eq!(fill(entry, &context), Err(ValueRefusal::Missing), "{entry}");
        }
    }

    #[test]
    fn a_value_has_at_most_its_limit() {
        let longest = "a".repeat(Limit::NativeValueBytes.max());
        assert_eq!(fill("{a}", &json!({"a": longest})), Ok(longest.clone()));
        let longer = json!({"a": longest + "a"});
        assert_eq!(fill("{a}", &longer), Err(ValueRefusal::TooLong));
    }

    #[test]
    fn a_value_never_starts_an_option() {
        for value in ["/admin", "-x", "--x", "@file", " /admin", "\u{2003}-x"] {
            let context = json!({"a": value, "b": "x"});
            for entry in ["{a}", " {a}", "{a}{b}"] {
                let refused = Err(ValueRefusal::Option);
                assert_eq!(fill(entry, &context), refused, "{entry}: {value}");
            }
            assert!(fill("--symbol={a}", &context).is_ok(), "{value}");
            assert!(fill("{b}{a}", &context).is_ok(), "{value}");
        }
        let refused = Err(ValueRefusal::Option);
        assert_eq!(fill("{a}", &json!({"a": -1})), refused);
    }

    #[test]
    fn a_character_that_may_end_an_argument_is_refused_and_no_other_is() {
        let refused = |c: char| {
            let filled = fill("a{a}", &json!({"a": format!("x{c}x")}));
            filled == Err(ValueRefusal::Character)
        };
        for c in [
            '"', '\n', '\0', '\u{7f}', '\u{85}', '\u{2033}', '\u{201e}', '\u{ff02}', '\u{ff3c}',
        ] {
            assert!(refused(c), "{c:?}");
        }
        for c in [
            '\\', '/', '-', '@', ' ', '\'', '&', '%', '|', '<', 'é', '東', '€',
        ] {
            assert!(!refused(c), "{c:?}");
        }
    }

    proptest! {
        #[test]
        fn an_entry_is_filled_as_it_is_written(
            parts in prop::collection::vec((any::<bool>(), "[a{}. ]{1,4}"), 0..6)
        ) {
            let (mut entry, mut argument) = (String::new(), String::new());
            for (is_value, text) in &parts {
                if *is_value {
                    entry.push_str("{v}");
                    argument.push('x');
                } else {
                    entry.push_str(&text.replace('{', "{{").replace('}', "}}"));
                    argument.push_str(text);
                }
            }
            prop_assert_eq!(fill(&entry, &json!({"v": "x"})), Ok(argument));
            let values = parts.iter().any(|(is_value, _)| *is_value);
            prop_assert_eq!(Template::read(&entry).unwrap().has_values(), values);
        }
    }
}
