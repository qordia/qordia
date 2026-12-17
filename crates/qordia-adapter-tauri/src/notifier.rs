//! The operating system's notifications.
//!
//! These go straight to the system, not through Tauri's notification plugin, which would replace
//! `window.Notification` in every app's page.

use std::path::PathBuf;
#[cfg(windows)]
use std::sync::{Arc, OnceLock};

use qordia_runtime::SystemNotifier;
use tauri::image::Image;

/// Shows notifications as the operating system's, each on a thread of Tauri's blocking pool.
#[derive(Debug)]
pub struct OsNotifier {
    /// The app id Windows shows them from, or PowerShell's when run from Cargo's target folder,
    /// as such a build has no installer to register its own.
    #[cfg(windows)]
    app_id: String,
    /// The icon toasts show as their app's.
    #[cfg(windows)]
    logo: Option<Arc<Logo>>,
}

impl OsNotifier {
    /// A notifier for the app `identifier`, as in its Tauri config.
    #[must_use]
    pub fn new(identifier: &str) -> Self {
        #[cfg(target_os = "macos")]
        {
            let app = if built_by_cargo() {
                "com.apple.Terminal"
            } else {
                identifier
            };
            if let Err(error) = notify_rust::set_application(app) {
                tracing::warn!(app, %error, "notifications may not show as the app's");
            }
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = identifier;
        Self {
            #[cfg(windows)]
            app_id: if built_by_cargo() {
                tauri_winrt_notification::Toast::POWERSHELL_APP_ID
            } else {
                identifier
            }
            .to_owned(),
            #[cfg(windows)]
            logo: None,
        }
    }

    /// Has Windows' toasts show `icon` as their app's, from a file it writes in `folder` before
    /// the first. Elsewhere notifications show the app's own icon.
    #[must_use]
    pub fn with_logo(self, icon: Option<&Image<'_>>, folder: Option<PathBuf>) -> Self {
        #[cfg(windows)]
        {
            let logo = icon.zip(folder).map(|(icon, folder)| Logo {
                icon: icon.clone().to_owned(),
                file: folder.join(LOGO),
                written: OnceLock::new(),
            });
            Self {
                logo: logo.map(Arc::new),
                ..self
            }
        }
        // Neither is needed where notifications show the app's own icon.
        #[cfg(not(windows))]
        {
            let _ = (icon, folder);
            self
        }
    }
}

impl SystemNotifier for OsNotifier {
    #[cfg(windows)]
    fn notify(&self, title: &str, body: &str) {
        use tauri_winrt_notification::{Duration, IconCrop, Toast};

        let (app_id, logo) = (self.app_id.clone(), self.logo.clone());
        let (title, body) = (title.to_owned(), body.to_owned());
        tauri::async_runtime::spawn_blocking(move || {
            // Silent and short, as notify-rust shows them.
            let toast = Toast::new(&app_id).title(&title).text1(&body);
            let mut toast = toast.sound(None).duration(Duration::Short);
            if let Some(file) = logo.as_deref().and_then(Logo::file) {
                toast = toast.icon(file, IconCrop::Square, "");
            }
            if let Err(error) = toast.show() {
                tracing::warn!(%error, "the system did not show a notification");
            }
        });
    }

    #[cfg(not(windows))]
    fn notify(&self, title: &str, body: &str) {
        let mut notification = notify_rust::Notification::new();
        notification.summary(title).body(body);
        tauri::async_runtime::spawn_blocking(move || {
            if let Err(error) = notification.show() {
                tracing::warn!(%error, "the system did not show a notification");
            }
        });
    }
}

/// Writes notifications to the log, for a headless desk, which shows nothing.
#[derive(Debug)]
pub struct LoggedNotifier;

impl SystemNotifier for LoggedNotifier {
    fn notify(&self, title: &str, body: &str) {
        tracing::info!(
            title,
            body,
            "a notification that a headless desk does not show"
        );
    }
}

/// The file of the toasts' logo, in the desk's folder.
#[cfg(windows)]
const LOGO: &str = "notification-logo.png";

/// The icon toasts show as their app's, and the file Windows reads it from, written once.
#[cfg(windows)]
#[derive(Debug)]
struct Logo {
    icon: Image<'static>,
    file: PathBuf,
    written: OnceLock<bool>,
}

#[cfg(windows)]
impl Logo {
    /// Its file, written if it is not yet, or `None` when it cannot be.
    fn file(&self) -> Option<&std::path::Path> {
        let written = self.written.get_or_init(|| {
            let wrote = write_png(&self.icon, &self.file);
            let wrote = wrote.inspect_err(|error| tracing::warn!(%error, "toasts show no logo"));
            wrote.is_ok()
        });
        written.then_some(self.file.as_path())
    }
}

/// Writes `icon` to `file` as a PNG image, in a folder it makes if need be.
#[cfg(windows)]
fn write_png(icon: &Image<'_>, file: &std::path::Path) -> image::ImageResult<()> {
    use image::ImageEncoder as _;

    let mut png = Vec::new();
    let (width, height, rgba) = (icon.width(), icon.height(), icon.rgba());
    image::codecs::png::PngEncoder::new(&mut png).write_image(
        rgba,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(file, png)?;
    Ok(())
}

/// Whether this executable runs from Cargo's `target/debug` or `target/release` folder.
#[cfg(any(windows, target_os = "macos"))]
fn built_by_cargo() -> bool {
    use std::ffi::OsStr;
    use std::path::Path;

    let exe = std::env::current_exe().unwrap_or_default();
    let mut folders = exe.ancestors().skip(1).map(Path::file_name);
    let (profile, target) = (folders.next().flatten(), folders.next().flatten());
    let profile = profile.and_then(OsStr::to_str);
    target == Some(OsStr::new("target")) && matches!(profile, Some("debug" | "release"))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_toasts_logo_is_written_once_as_a_png_of_the_icon() {
        let folder = tempfile::tempdir().unwrap();
        let rgba = [255, 0, 0, 255].repeat(6);
        let icon = Image::new_owned(rgba, 3, 2);
        let notifier =
            OsNotifier::new("acme").with_logo(Some(&icon), Some(folder.path().join("desk")));
        let logo = notifier.logo.unwrap();
        let file = logo.file().unwrap().to_owned();
        assert_eq!(file, folder.path().join("desk").join(LOGO));
        let decoded = image::load_from_memory(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (3, 2));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(logo.file(), Some(file.as_path()), "written once");
        assert!(!file.exists());

        let unwritable = OsNotifier::new("acme").with_logo(
            Some(&Image::new_owned(vec![0; 4], 1, 1)),
            Some(folder.path().join(LOGO).join("under a file")),
        );
        std::fs::write(folder.path().join(LOGO), b"a file").unwrap();
        assert_eq!(unwritable.logo.unwrap().file(), None);
        assert!(
            OsNotifier::new("acme")
                .with_logo(None, Some(folder.path().into()))
                .logo
                .is_none()
        );
    }
}
