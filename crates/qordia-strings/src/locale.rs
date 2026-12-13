//! A locale, and the locales to take a string from when it has none.

use core::fmt;

/// The locale every module has its strings in, which every chain ends with.
const FALLBACK: &str = "en";

/// Most subtags a locale keeps after its language.
const MAX_SUBTAGS: usize = 6;

/// Longest name of a locale read, in bytes.
const MAX_LENGTH: usize = 64;

/// A locale, as BCP 47 names one, such as `fr-CA` or `zh-Hant-TW`: a language, then a script, a
/// region and variants, each in its usual case. Extensions and private use, such as
/// `-u-ca-buddhist`, are left off.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Locale(String);

impl Locale {
    /// The locale `raw` names, its subtags joined by `-` or `_`, such as `fr-CA` or `en_US`.
    ///
    /// # Errors
    ///
    /// Why `raw` names none, for people.
    pub fn parse(raw: &str) -> Result<Self, String> {
        if raw.len() > MAX_LENGTH {
            return Err(format!("a locale is at most {MAX_LENGTH} bytes"));
        }
        let wrong = || format!("`{raw}` is not a locale, such as `fr` or `fr-CA`");
        let mut subtags = raw.split(['-', '_']);
        let language = subtags.next().unwrap_or_default();
        let letters = language.bytes().all(|byte| byte.is_ascii_alphabetic());
        if !(2..=3).contains(&language.len()) || !letters {
            return Err(wrong());
        }
        let mut tag = language.to_ascii_lowercase();
        let mut last = Kind::Language;
        for subtag in subtags.take(MAX_SUBTAGS) {
            // An extension or private use, which the rest belongs to.
            if subtag.len() == 1 {
                break;
            }
            let kind = Kind::of(subtag).filter(|kind| kind.may_follow(last));
            let kind = kind.ok_or_else(wrong)?;
            tag.push('-');
            tag.push_str(&kind.cased(subtag));
            last = kind;
        }
        Ok(Self(tag))
    }

    /// English, `en`: the locale every module has its strings in, which every chain ends with.
    #[must_use]
    pub fn fallback() -> Self {
        Self(FALLBACK.to_owned())
    }

    /// Its name, such as `fr-CA`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The locales to take a string from, in order: this one, each more general one, then
    /// [`fallback`](Self::fallback), such as `fr-CA`, `fr`, `en`. A locale with a script and a
    /// region, as systems name them, also gives the two without the script, which catalogs are
    /// often named for, before the language alone: `zh-Hans-CN`, `zh-Hans`, `zh-CN`, `zh`, `en`.
    #[must_use]
    pub fn chain(&self) -> Vec<Self> {
        let mut chain = vec![self.clone()];
        let mut tag = self.0.as_str();
        for _ in 0..MAX_SUBTAGS {
            let Some((general, _)) = tag.rsplit_once('-') else {
                break;
            };
            chain.push(Self(general.to_owned()));
            tag = general;
        }
        let mut subtags = self.0.split('-').skip(1);
        let script = subtags.next().and_then(Kind::of) == Some(Kind::Script);
        let region = subtags
            .next()
            .filter(|region| Kind::of(region) == Some(Kind::Region));
        if let Some(region) = region.filter(|_| script) {
            chain.insert(chain.len() - 1, Self(format!("{tag}-{region}")));
        }
        if tag != FALLBACK {
            chain.push(Self::fallback());
        }
        chain
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a subtag after the language is, in the order they come.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Language,
    Script,
    Region,
    Variant,
}

impl Kind {
    /// What `subtag` is, from its length and characters, if anything.
    fn of(subtag: &str) -> Option<Self> {
        let bytes = subtag.as_bytes();
        let letters = bytes.iter().all(u8::is_ascii_alphabetic);
        let digits = bytes.iter().all(u8::is_ascii_digit);
        let alphanumeric = bytes.iter().all(u8::is_ascii_alphanumeric);
        let digit_first = bytes.first().is_some_and(u8::is_ascii_digit);
        match bytes.len() {
            2 if letters => Some(Self::Region),
            3 if digits => Some(Self::Region),
            4 if letters => Some(Self::Script),
            4 if digit_first && alphanumeric => Some(Self::Variant),
            5..=8 if alphanumeric => Some(Self::Variant),
            _ => None,
        }
    }

    /// Whether a subtag of this kind may come after one of kind `last`: in order, and only
    /// variants more than once.
    fn may_follow(self, last: Self) -> bool {
        self > last || (self == Self::Variant && last == Self::Variant)
    }

    /// `subtag` in its usual case: `Hant`, `TW`, `fonipa`.
    fn cased(self, subtag: &str) -> String {
        match self {
            Self::Script => subtag
                .chars()
                .enumerate()
                .map(|(at, c)| {
                    if at == 0 {
                        c.to_ascii_uppercase()
                    } else {
                        c.to_ascii_lowercase()
                    }
                })
                .collect(),
            Self::Region => subtag.to_ascii_uppercase(),
            Self::Language | Self::Variant => subtag.to_ascii_lowercase(),
        }
    }
}
