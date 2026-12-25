//! What the desk tells the user and asks them, in dialogs, and on stderr for a script.

use std::collections::BTreeSet;

use tauri::{Runtime, WebviewWindow};

use qordia_windows::Question;

/// Most hosts that the question about a link names, so that its buttons stay on the screen.
const MOST_HOSTS: usize = 8;

/// Asks whether to open a desk that came from a `qordia://` link, which any web page can open.
/// `hosts` are those its agents may call through the desk.
#[must_use]
pub fn confirm_link(origin: &str, name: &str, hosts: &BTreeSet<&str>) -> bool {
    let answer = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Warning)
        .set_title("Open a desk from a link?")
        .set_description(link_question(origin, name, hosts))
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show();
    answer == rfd::MessageDialogResult::Ok
}

/// The question of [`confirm_link`]. The origin leads, because the desk's name is the manifest's own
/// claim, and what the manifest can make long comes last.
fn link_question(origin: &str, name: &str, hosts: &BTreeSet<&str>) -> String {
    let question = format!(
        "{origin} wants to open the desk \u{201c}{name}\u{201d}.\n\nOpen it only if you trust this site."
    );
    if hosts.is_empty() {
        return question;
    }
    let shown: Vec<&str> = hosts.iter().take(MOST_HOSTS).copied().collect();
    let shown = shown.join(", ");
    let more = match hosts.len().saturating_sub(MOST_HOSTS) {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!("{question}\n\nIts AI agents may send data to {shown}{more}.")
}

/// Asks the user `question` in a dialog over `window`, and waits for the answer. The answer that
/// changes nothing comes first, so it is what Enter gives, and what closing the dialog gives too.
pub(crate) fn answers<R: Runtime>(window: &WebviewWindow<R>, question: Question) -> bool {
    let Question {
        title,
        text,
        yes,
        no,
    } = question;
    let answer = rfd::MessageDialog::new()
        .set_parent(window)
        .set_level(rfd::MessageLevel::Warning)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::OkCancelCustom(no, yes.clone()))
        .show();
    answer == rfd::MessageDialogResult::Custom(yes)
}

/// Tells the user what happened, in a dialog: `Ok` as news, `Err` as a failure.
pub fn tell(told: &Result<String, String>) {
    match told {
        Ok(message) => dialog(rfd::MessageLevel::Info, message),
        Err(message) => dialog(rfd::MessageLevel::Error, message),
    }
}

/// Writes what a command was `told`, as `--diagnostics` and `--rollback` are, on stderr, and shows it
/// in a dialog only where there is no stderr, so that a script that reads stderr is not held up.
pub fn tell_once(told: &Result<String, String>) {
    let (Ok(message) | Err(message)) = told;
    eprintln!("qordia: {message}");
    if no_stderr() {
        tell(told);
    }
}

/// Whether this program has no stderr, as a release build on Windows, which is no console program,
/// has none when started from Explorer, `start` or `Start-Process` without a redirect.
fn no_stderr() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        std::io::stderr().as_raw_handle().is_null()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Reports a failure to start: in the log, on stderr, and, unless the desk runs `headless` for a
/// script, in a dialog in release builds, which have no console on Windows.
pub fn report_failure(message: &str, headless: bool) {
    tracing::error!("cannot start: {message}");
    eprintln!("qordia: {message}");
    if cfg!(not(debug_assertions)) && !headless {
        dialog(rfd::MessageLevel::Error, message);
    }
}

/// Shows `message` in a dialog at `level`, until the user closes it.
fn dialog(level: rfd::MessageLevel, message: &str) {
    rfd::MessageDialog::new()
        .set_level(level)
        .set_title("Qordia")
        .set_description(message)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_where_the_desks_agents_send_data() {
        let ask = |hosts| link_question("https://acme.example", "Acme", &hosts);
        let plain = "https://acme.example wants to open the desk \u{201c}Acme\u{201d}.\n\nOpen it only if you trust this site.";
        assert_eq!(ask(BTreeSet::new()), plain);
        let all = [
            "a.example",
            "b.example",
            "c.example",
            "d.example",
            "e.example",
            "f.example",
            "g.example",
            "h.example",
            "i.example",
            "j.example",
        ];
        let few = ask(BTreeSet::from_iter(all[..2].iter().copied()));
        assert_eq!(
            few,
            format!("{plain}\n\nIts AI agents may send data to a.example, b.example.")
        );
        let many = ask(BTreeSet::from(all));
        assert!(many.ends_with("g.example, h.example and 2 more."), "{many}");
    }
}
