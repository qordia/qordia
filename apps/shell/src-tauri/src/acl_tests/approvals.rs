//! Acceptance: the window in which the user approves what an agent does can call nothing.

use super::*;

#[test]
fn an_approvals_window_calls_nothing() {
    let desk = desk();
    let window = "approval-00000000-0000-7000-8000-000000000001";
    let page = if cfg!(windows) {
        "http://qordia-theme.localhost/approval/1"
    } else {
        "qordia-theme://localhost/approval/1"
    };
    let commands = [LIST, LAUNCH, POST, CLOSE, SESSION, NOTIFY, ANSWER, STRINGS];
    let cases = commands.map(|command| ("an approval's page", window, page, command));
    assert_denied(&desk, &cases);
    let cases = commands.map(|command| ("a page of the shell's", window, local_page(), command));
    assert_denied(&desk, &cases);
}
