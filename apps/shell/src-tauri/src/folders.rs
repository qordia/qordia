//! The folders the runtime keeps things in on this computer.

use std::path::PathBuf;

use qordia_adapter_audit::LocalFolder;

/// The folder of the modules that come with the runtime, among its bundled resources, if it can
/// be found.
pub(crate) fn own_modules<R: tauri::Runtime>(context: &tauri::Context<R>) -> Option<PathBuf> {
    resources(context).map(|resources| resources.join("modules"))
}

/// The folder among the runtime's resources where `qordia package --installer` puts the desk, if
/// it can be found. It is apart from the runtime's own modules, so the desk's modules never count
/// as the runtime's.
pub(crate) fn installed_desk<R: tauri::Runtime>(context: &tauri::Context<R>) -> Option<PathBuf> {
    resources(context).map(|resources| resources.join("desk"))
}

/// The file with the licences of the packages of others in the runtime, which a release has.
pub(crate) fn notices<R: tauri::Runtime>(context: &tauri::Context<R>) -> Option<PathBuf> {
    let file = resources(context)?.join("licenses/THIRD_PARTY_NOTICES.txt");
    file.is_file().then_some(file)
}

/// The folder of the runtime's bundled resources, as Tauri finds it: its program's on Windows, and
/// its app's `Contents/Resources` on macOS.
fn resources<R: tauri::Runtime>(context: &tauri::Context<R>) -> Option<PathBuf> {
    let env = tauri::Env::default();
    match tauri::utils::platform::resource_dir(context.package_info(), &env) {
        Ok(resources) => Some(resources),
        Err(error) => {
            tracing::warn!(%error, "cannot find the runtime's resources");
            None
        }
    }
}

/// The folder `name` among the local data of `context`'s identifier, where Tauri keeps the rest,
/// if it can be found. Without it, `lost` is what the runtime goes without.
pub(crate) fn local_folder<R: tauri::Runtime>(
    context: &tauri::Context<R>,
    name: &str,
    lost: &str,
) -> Option<PathBuf> {
    let local = local(context);
    if local.is_none() {
        tracing::error!("cannot find the folder for local data, so {lost}");
    }
    local.map(|local| local.join(name))
}

/// What `context`'s runtime keeps.
pub(crate) fn kept<R: tauri::Runtime>(context: &tauri::Context<R>) -> LocalFolder {
    LocalFolder::new(context.package_info().version.to_string())
}

/// The folder of `context`'s identifier among the local data, if it can be found.
fn local<R: tauri::Runtime>(context: &tauri::Context<R>) -> Option<PathBuf> {
    dirs::data_local_dir().map(|local| local.join(&context.config().identifier))
}
