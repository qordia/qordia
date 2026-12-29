//! Build script: generates one `allow-<command>` permission per IPC command, from the
//! command list in `qordia-permissions` and those of the strips of tabs, for tauri-build to put in the
//! app's ACL.
#![forbid(unsafe_code)]

fn main() {
    let commands = qordia_permissions::Command::ALL.iter();
    let names = commands.map(|command| command.name());
    let names: Vec<_> = names
        .chain(["watch_strip", "lay_strip", "ask_strip"])
        .collect();
    tauri_plugin::Builder::new(&names).build();
}
