//! The locale the user asks the system's apps to show, which the desk shows unless the user picks
//! another, and the time as the system shows it.

use qordia_core::Timestamp;
use qordia_strings::Locale;

/// The locale the system shows, if known: the first of the user's languages on Windows and macOS,
/// and elsewhere the first that `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` or `LANG` names.
#[must_use]
pub fn system_locale() -> Option<Locale> {
    let found = sys_locale::get_locale();
    let locale = found.as_deref().and_then(|tag| Locale::parse(tag).ok());
    if locale.is_none() {
        tracing::info!(
            ?found,
            "the system's locale is not known, so the desk shows English"
        );
    }
    locale
}

/// The time of day of `at` where the user is, such as `14:03`, as Windows writes it for them.
#[cfg(windows)]
pub(crate) fn clock_time(at: Timestamp) -> Option<String> {
    use windows::Foundation::DateTime;
    use windows::Globalization::DateTimeFormatting::DateTimeFormatter;

    let time = DateTime {
        UniversalTime: ticks(at)?,
    };
    let written = DateTimeFormatter::ShortTime().and_then(|as_clock| as_clock.Format(time));
    let written = written.inspect_err(|error| tracing::debug!(%error, "cannot write a time"));
    written.ok().map(|time| time.to_string())
}

/// `at` as `WinRT` counts time: in units of 100 nanoseconds since 1601.
#[cfg(windows)]
fn ticks(at: Timestamp) -> Option<i64> {
    const EPOCH: i64 = 116_444_736_000_000_000;
    let since = at.as_signed_millis().checked_mul(10_000)?;
    EPOCH.checked_add(since)
}

/// The time of day of `at` where the user is, such as `14:03`, as macOS writes it for them.
#[cfg(target_os = "macos")]
pub(crate) fn clock_time(at: Timestamp) -> Option<String> {
    use objc2_foundation::{NSDate, NSDateFormatter, NSDateFormatterStyle};

    let seconds = u32::try_from(at.as_millis() / 1000).ok()?;
    let written = NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(
        &NSDate::dateWithTimeIntervalSince1970(seconds.into()),
        NSDateFormatterStyle::NoStyle,
        NSDateFormatterStyle::ShortStyle,
    );
    Some(written.to_string())
}

/// Nothing writes a time for the user elsewhere.
#[cfg(not(any(windows, target_os = "macos")))]
pub(crate) const fn clock_time(_: Timestamp) -> Option<String> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_the_same_as_winrt_counts_it() {
        assert_eq!(ticks(Timestamp::EPOCH), Some(116_444_736_000_000_000));
        let minute = Timestamp::from_millis(60_000);
        assert_eq!(ticks(minute), Some(116_444_736_600_000_000));
        assert!(clock_time(minute).is_some_and(|time| time.contains("01")));
    }
}
