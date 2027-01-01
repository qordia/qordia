//! The arguments of a native app: one line in the manifest, as FDC3's App Directory has it, and a
//! list everywhere else. A line is split as programs on Windows split theirs, by the rules of
//! Microsoft's C runtime: <https://learn.microsoft.com/cpp/c-language/parsing-c-command-line-arguments>.

use core::iter::Peekable;
use core::str::Chars;

use qordia_core::Limit;

/// Why a line of arguments cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ArgumentsError {
    /// It is longer than [`Limit::NativeArgumentsBytes`].
    #[error("the arguments are longer than {} bytes", Limit::NativeArgumentsBytes.max())]
    TooLong,
    /// It has more than [`Limit::NativeArguments`].
    #[error("there are more than {} arguments", Limit::NativeArguments.max())]
    TooMany,
    /// It has a control character other than a tab.
    #[error("the arguments have a control character, such as a line break")]
    Control,
    /// A `"` is opened and never closed.
    #[error("a `\"` in the arguments is not closed")]
    Unclosed,
}

/// The arguments in `line`. Spaces and tabs part them, except between two `"`. There, `""` is a `"`.
/// A `\"` is a `"` anywhere, and `\` is itself unless a `"` follows: then each `\\` is one `\`.
///
/// # Errors
///
/// [`ArgumentsError`] for a line past a limit, with a control character, or with an open `"`.
pub fn split_arguments(line: &str) -> Result<Vec<String>, ArgumentsError> {
    let length = Limit::NativeArgumentsBytes.check(line.len());
    length.map_err(|_| ArgumentsError::TooLong)?;
    if line.chars().any(|c| c.is_control() && c != '\t') {
        return Err(ArgumentsError::Control);
    }
    let mut split = Split::default();
    let mut rest = line.chars().peekable();
    while let Some(c) = rest.next() {
        split.take(c, &mut rest)?;
    }
    split.finish()
}

/// A line of arguments, read up to some character.
#[derive(Default)]
struct Split {
    arguments: Vec<String>,
    /// The argument being read, if one has begun.
    current: Option<String>,
    /// How many `\` came last.
    slashes: usize,
    /// Whether it is between two `"`.
    quoted: bool,
}

impl Split {
    /// Takes `c`, which `rest` follows.
    fn take(&mut self, c: char, rest: &mut Peekable<Chars<'_>>) -> Result<(), ArgumentsError> {
        match c {
            '\\' => self.slashes += 1,
            '"' => self.quote(rest),
            ' ' | '\t' if !self.quoted => {
                self.keep_slashes(1);
                self.end()?;
            }
            _ => {
                self.keep_slashes(1);
                self.current.get_or_insert_default().push(c);
            }
        }
        Ok(())
    }

    /// Takes a `"`, and the one after it where the two are one.
    fn quote(&mut self, rest: &mut Peekable<Chars<'_>>) {
        let escaped = self.slashes % 2 == 1;
        self.keep_slashes(2);
        let current = self.current.get_or_insert_default();
        if escaped || (self.quoted && rest.next_if_eq(&'"').is_some()) {
            current.push('"');
        } else {
            self.quoted = !self.quoted;
        }
    }

    /// Writes one `\` for each `per` that came last.
    fn keep_slashes(&mut self, per: usize) {
        let slashes = core::mem::take(&mut self.slashes);
        if slashes > 0 {
            let current = self.current.get_or_insert_default();
            current.extend(core::iter::repeat_n('\\', slashes / per));
        }
    }

    /// Ends the argument being read, if there is one.
    fn end(&mut self) -> Result<(), ArgumentsError> {
        if let Some(argument) = self.current.take() {
            let count = Limit::NativeArguments.check(self.arguments.len() + 1);
            count.map_err(|_| ArgumentsError::TooMany)?;
            self.arguments.push(argument);
        }
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<String>, ArgumentsError> {
        if self.quoted {
            return Err(ArgumentsError::Unclosed);
        }
        self.keep_slashes(1);
        self.end()?;
        Ok(self.arguments)
    }
}

/// The line that programs split into `arguments` again, whichever of Windows' two parsers they use:
/// it has no `""` inside quotes, which those read differently. An argument is in quotes unless each of its
/// characters is plain everywhere. Programs made for Cygwin take `'` for a quote and `*` for the files of a
/// folder, and Windows turns some characters outside ASCII into a space for those that read an ANSI code
/// page.
#[must_use]
pub fn join_arguments(arguments: &[String]) -> String {
    let mut line = String::new();
    for argument in arguments {
        if !line.is_empty() {
            line.push(' ');
        }
        let plain = |c: char| c.is_ascii_alphanumeric() || r"-_.:/\=,+@%".contains(c);
        if !argument.is_empty() && argument.chars().all(plain) {
            line.push_str(argument);
        } else {
            quote(argument, &mut line);
        }
    }
    line
}

/// Writes `argument` between two `"`, with a `\` before each `"` in it and before each `\` that a `"`
/// follows.
fn quote(argument: &str, line: &mut String) {
    line.push('"');
    let mut slashes = 0;
    for c in argument.chars() {
        if c == '"' {
            line.extend(core::iter::repeat_n('\\', slashes + 1));
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
        line.push(c);
    }
    line.extend(core::iter::repeat_n('\\', slashes));
    line.push('"');
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn a_line_splits_as_programs_split_it() {
        let cases: [(&str, &[&str]); 14] = [
            ("", &[]),
            ("  \t ", &[]),
            ("/desk london", &["/desk", "london"]),
            (r#"/desk "New York""#, &["/desk", "New York"]),
            (r#"/name:"Acme Ltd" x"#, &["/name:Acme Ltd", "x"]),
            (r#""" a"#, &["", "a"]),
            (r#""a""b c""#, &["a\"b c"]),
            (r#"a\"b"#, &["a\"b"]),
            (r#""C:\Some Folder\\" b"#, &[r"C:\Some Folder\", "b"]),
            (r"C:\x\ \\server\y", &[r"C:\x\", r"\\server\y"]),
            // The examples of Microsoft's page.
            (r#""a b c" d e"#, &["a b c", "d", "e"]),
            (r#""ab\"c" "\\" d"#, &["ab\"c", "\\", "d"]),
            (r#"a\\\b d"e f"g h"#, &[r"a\\\b", "de fg", "h"]),
            (r#"a\\\"b "zürich é""#, &["a\\\"b", "zürich é"]),
        ];
        for (line, arguments) in cases {
            assert_eq!(split_arguments(line).unwrap(), arguments, "{line}");
        }
    }

    #[test]
    fn what_some_programs_read_as_more_than_text_is_in_quotes() {
        let joined = |argument: &str| join_arguments(&[argument.to_owned()]);
        for plain in ["/desk", r"C:\x-1.0\", "--a=b,c", "%PATH%", "@me", "a+b_c"] {
            assert_eq!(joined(plain), plain);
        }
        for special in [
            "", "a b", "*", "?", "'A", "~", "{a,b}", "[a]", "(x)", "$A", "`a`", "é",
        ] {
            assert_eq!(joined(special), format!("\"{special}\""));
        }
    }

    #[test]
    fn a_line_past_a_limit_or_that_nobody_meant_is_refused() {
        let line = |count: usize| vec!["a"; count].join(" ");
        let most = Limit::NativeArguments.max();
        assert_eq!(split_arguments(&line(most)).unwrap().len(), most);
        let longest = Limit::NativeArgumentsBytes.max();
        assert!(split_arguments(&"a".repeat(longest)).is_ok());
        for (line, error) in [
            (line(most + 1), ArgumentsError::TooMany),
            ("a".repeat(longest + 1), ArgumentsError::TooLong),
            ("a\nb".to_owned(), ArgumentsError::Control),
            ("a\0b".to_owned(), ArgumentsError::Control),
            (r#"/desk "New York"#.to_owned(), ArgumentsError::Unclosed),
        ] {
            assert_eq!(split_arguments(&line), Err(error));
        }
    }

    proptest! {
        #[test]
        fn a_list_joined_splits_into_itself(
            arguments in prop::collection::vec(r#"[ \t"\\/a-cé-]{0,12}"#, 0..12)
        ) {
            prop_assert_eq!(split_arguments(&join_arguments(&arguments)), Ok(arguments));
        }

        #[test]
        fn no_line_makes_more_than_the_limits_allow(line in r#"[ "\\a]{0,300}"#) {
            if let Ok(arguments) = split_arguments(&line) {
                prop_assert!(arguments.len() <= Limit::NativeArguments.max());
                prop_assert!(arguments.iter().map(String::len).sum::<usize>() <= line.len());
            }
        }
    }
}
