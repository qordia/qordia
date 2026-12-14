//! Build script: generates one `allow-<command>` permission per IPC command, from the
//! command list in `qordia-permissions`, for tauri-build to put in the app's ACL.
#![forbid(unsafe_code)]

fn main() {
    let commands = qordia_permissions::Command::ALL.iter();
    let names: Vec<_> = commands.map(|command| command.name()).collect();
    tauri_plugin::Builder::new(&names).build();
}
