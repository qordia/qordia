//! The desktop around a desk: its icon, the prompt for desks opened from links, start-up failure
//! reports, and staying in the tray when the last window closes.

#[cfg(windows)]
use core::time::Duration;
#[cfg(windows)]
use std::sync::mpsc::SyncSender;
#[cfg(windows)]
use std::thread;

use tauri::image::Image;
use tauri::{AppHandle, RunEvent, Runtime};

use qordia_core::Limit;
use qordia_runtime::Runtime as Desk;

use crate::desk;

/// Has the runtime do `this`, off the event loop, which it may be waiting for.
pub fn with_desk<R: Runtime>(app: &AppHandle<R>, this: impl FnOnce(&Desk) + Send + 'static) {
    if let Some(desk) = desk(app) {
        tauri::async_runtime::spawn_blocking(move || this(&desk));
    }
}

/// An icon of the desk from PNG or ICO bytes, or `None` to keep the runtime's own icon. One wider
/// or taller than [`Limit::IconSide`] is refused before it is decoded.
#[must_use]
pub fn icon(bytes: &[u8]) -> Option<Image<'static>> {
    decoded(bytes)
        .inspect_err(|error| tracing::warn!(%error, "cannot decode an icon of the desk"))
        .ok()
}

fn decoded(bytes: &[u8]) -> image::ImageResult<Image<'static>> {
    let side = u32::try_from(Limit::IconSide.max()).unwrap_or(u32::MAX);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(limits);
    let rgba = reader.decode()?.into_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(Image::new_owned(rgba.into_raw(), width, height))
}

/// The run-loop handler: closing the last window keeps the desk in the tray, and only an
/// explicit exit (Quit) ends it.
pub fn keep_running_in_tray<R: Runtime>(_app: &AppHandle<R>, event: RunEvent) {
    if let RunEvent::ExitRequested {
        code: None, api, ..
    } = event
    {
        api.prevent_exit();
    }
}

/// Whether `event` ends the desk: an explicit exit, unlike the last window closing.
#[must_use]
pub fn desk_ends(event: &RunEvent) -> bool {
    matches!(
        event,
        RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit
    )
}

/// Runs `beat` on a thread of its own, again and again, `every` after the last, but only once the
/// event loop of `app` has answered. Until `beat` returns `false`, or the event loop ends.
#[cfg(windows)]
pub fn while_responsive<R: Runtime>(
    app: &AppHandle<R>,
    every: Duration,
    mut beat: impl FnMut() -> bool + Send + 'static,
) {
    let app = app.clone();
    let beating = move || {
        loop {
            if !runs(&app) || !beat() {
                return;
            }
            thread::sleep(every);
        }
    };
    let thread = thread::Builder::new().name("qordia-beat".to_owned());
    if let Err(error) = thread.spawn(beating) {
        tracing::warn!(%error, "nothing tells that the event loop runs");
    }
}

/// Whether the event loop of `app` runs: it waits until the loop answers.
#[cfg(windows)]
fn runs<R: Runtime>(app: &AppHandle<R>) -> bool {
    let ask = |answer: SyncSender<()>| {
        app.run_on_main_thread(move || {
            answer.try_send(()).ok();
        })
    };
    crate::environment::answered(ask).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG image of `width` by `height` transparent pixels.
    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        let image = image::RgbaImage::new(width, height);
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn icons_decode_up_to_the_limit_on_their_side() {
        let side = u32::try_from(Limit::IconSide.max()).unwrap();
        let decoded = icon(&png(side, 2)).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (side, 2));
        assert!(icon(&png(side + 1, 2)).is_none());
        assert!(icon(&png(2, side + 1)).is_none());
        assert!(icon(b"not an image").is_none());
    }
}
