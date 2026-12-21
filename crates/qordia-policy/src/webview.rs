//! The oldest WebView2 that the runtime runs on, on Windows, and what it says when there is none
//! as new.

/// The oldest WebView2 with every interface the runtime uses: `ICoreWebView2_20`,
/// `ICoreWebView2Environment13` and `ICoreWebView2FrameInfo2` came in WebView2's SDK 1.0.2210.55,
/// which needs this.
pub const WEBVIEW2_MINIMUM: &str = "120.0.2210.55";

/// Where Microsoft's Evergreen WebView2 Runtime is downloaded from.
const DOWNLOAD: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";

/// Why this computer's WebView2 cannot show the desk's windows.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WebView2Refusal {
    /// None can be found.
    #[error(
        "WebView2 cannot be found, and Qordia needs {minimum} or later to show the desk's \
         windows: install its Evergreen Runtime from {DOWNLOAD}, or ask your IT team, who may have \
         set the WebView2 it runs on"
    )]
    Missing {
        /// The oldest WebView2 that would do.
        minimum: String,
    },
    /// It is older than the oldest that would do.
    #[error(
        "WebView2 {found} is on this computer, and Qordia needs {minimum} or later to show the \
         desk's windows: update it from {DOWNLOAD}, or ask your IT team, who may hold its updates \
         back or have set the WebView2 it runs on"
    )]
    TooOld {
        /// The version found.
        found: String,
        /// The oldest that would do.
        minimum: String,
    },
}

/// Checks that WebView2 at the version `found`, if any is, is `minimum` or later. Windows names a
/// version as "131.0.2903.70", or "132.0.2957.11 beta" on a preview channel; one that cannot be
/// read is not enough.
///
/// # Errors
///
/// [`WebView2Refusal`] when none is found, or it is older.
pub fn check_webview2(found: Option<&str>, minimum: &str) -> Result<(), WebView2Refusal> {
    let minimum = minimum.to_owned();
    let Some(found) = found else {
        return Err(WebView2Refusal::Missing { minimum });
    };
    match (numbers(found), numbers(&minimum)) {
        (Some(version), Some(least)) if version >= least => Ok(()),
        _ => Err(WebView2Refusal::TooOld {
            found: found.to_owned(),
            minimum,
        }),
    }
}

/// The four numbers of `version`, before any channel's name.
fn numbers(version: &str) -> Option<[u32; 4]> {
    let mut parts = version.split_whitespace().next()?.split('.');
    let mut numbers = [0; 4];
    for number in &mut numbers {
        *number = parts.next()?.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enough(version: &str) -> bool {
        check_webview2(Some(version), WEBVIEW2_MINIMUM).is_ok()
    }

    #[test]
    fn each_part_counts_in_turn() {
        for version in [
            WEBVIEW2_MINIMUM,
            "143.0.3650.96",
            "120.0.2210.61",
            "120.0.2300.0",
        ] {
            assert!(enough(version), "{version}");
        }
        for version in ["120.0.2210.54", "119.0.9999.99", "99.0.1150.30"] {
            assert!(!enough(version), "{version}");
        }
    }

    #[test]
    fn a_preview_channel_counts_by_its_numbers() {
        assert!(enough("161.0.4465.0 dev"));
        assert!(!enough("118.0.2088.11 beta"));
    }

    #[test]
    fn a_version_that_cannot_be_read_is_not_enough() {
        for version in [
            "",
            "0",
            "131.0.2903",
            "131.0.2903.70.1",
            "131.x.2903.70",
            "-1.0.0.0",
        ] {
            assert!(!enough(version), "{version}");
        }
        assert!(check_webview2(Some("131.0.2903.70"), "latest").is_err());
    }

    #[test]
    fn an_older_one_is_named_with_the_minimum_and_where_to_update_it() {
        let refused = check_webview2(Some("110.0.1587.41"), "120.0.2210.55").unwrap_err();
        let message = refused.to_string();
        assert!(message.starts_with("WebView2 110.0.1587.41 is on this computer"));
        assert!(message.contains("needs 120.0.2210.55 or later"));
        assert!(message.contains(DOWNLOAD));
    }

    #[test]
    fn none_found_says_where_to_install_it() {
        let message = check_webview2(None, "120.0.2210.55")
            .unwrap_err()
            .to_string();
        assert!(message.starts_with("WebView2 cannot be found, and Qordia needs 120.0.2210.55"));
        assert!(message.contains("install its Evergreen Runtime"));
    }
}
