//! The icon of a user channel before the title of an app's window, in place of the desk's, which the
//! taskbar and Alt+Tab keep. On Windows only: title bars have no such icon elsewhere.

use qordia_windows::ChannelIcon;
use tauri::{Runtime, Window};

/// Shows `icon` before the title of `window`, or the desk's again with `None`. On the event loop only.
#[cfg(not(windows))]
pub(crate) const fn show<R: Runtime>(_: &Window<R>, _: Option<ChannelIcon>) {}

#[cfg(windows)]
pub(crate) use on_windows::{TaskbarIcon, show};

#[cfg(windows)]
mod on_windows {
    use std::error::Error;
    use std::sync::OnceLock;

    use qordia_core::Srgb8;
    use qordia_sys_windows::BigIcon;
    use qordia_theme::ink_on;
    use tauri::image::Image;
    use tauri::{LogicalSize, Manager};

    use super::{ChannelIcon, Runtime, Window};

    /// The side of a title bar's icon in logical pixels.
    const SIDE: u32 = 16;
    /// The digits' strokes in a box 10 wide and 14 high, each drawn without lifting the pen.
    const DIGITS: [&[(f64, f64)]; 8] = [
        &[(2.2, 2.8), (5.6, 0.0), (5.6, 14.0)],
        &[
            (0.9, 3.4),
            (1.9, 1.2),
            (4.9, 0.0),
            (7.9, 1.1),
            (9.0, 3.7),
            (7.9, 6.5),
            (0.8, 14.0),
            (9.4, 14.0),
        ],
        &[
            (0.9, 0.0),
            (8.8, 0.0),
            (4.6, 5.5),
            (7.8, 6.6),
            (9.2, 9.6),
            (7.9, 12.7),
            (4.8, 14.0),
            (0.6, 12.2),
        ],
        &[(7.0, 14.0), (7.0, 0.0), (0.4, 9.8), (9.8, 9.8)],
        &[
            (8.7, 0.0),
            (1.7, 0.0),
            (1.2, 6.4),
            (4.8, 5.2),
            (7.9, 6.4),
            (9.2, 9.5),
            (7.9, 12.7),
            (4.7, 14.0),
            (0.7, 12.4),
        ],
        &[
            (7.2, 0.0),
            (2.2, 6.6),
            (0.9, 9.8),
            (2.1, 12.8),
            (5.0, 14.0),
            (7.9, 12.8),
            (9.1, 9.8),
            (7.9, 6.9),
            (5.0, 5.7),
            (2.2, 6.6),
        ],
        &[(0.6, 0.0), (9.3, 0.0), (3.9, 14.0)],
        &[
            (5.0, 6.4),
            (2.4, 5.4),
            (1.5, 3.2),
            (2.4, 1.0),
            (5.0, 0.0),
            (7.6, 1.0),
            (8.5, 3.2),
            (7.6, 5.4),
            (5.0, 6.4),
            (2.0, 7.6),
            (0.8, 10.2),
            (2.0, 12.9),
            (5.0, 14.0),
            (8.0, 12.9),
            (9.2, 10.2),
            (8.0, 7.6),
            (5.0, 6.4),
        ],
    ];

    /// The desk's icon, for the taskbar and Alt+Tab, which otherwise take the title bar's.
    #[derive(Default)]
    pub(crate) struct TaskbarIcon(OnceLock<BigIcon>);

    pub(crate) fn show<R: Runtime>(window: &Window<R>, icon: Option<ChannelIcon>) {
        let shown = match icon {
            Some(icon) => put(window, icon),
            None => take_off(window).map_err(Into::into),
        };
        if let Err(error) = shown {
            let label = window.label();
            tracing::warn!(label, %error, "cannot change the icon in a title bar");
        }
    }

    fn put<R: Runtime>(window: &Window<R>, icon: ChannelIcon) -> Result<(), Box<dyn Error>> {
        let hwnd = window.hwnd()?.0.addr();
        let taskbar = &window.state::<TaskbarIcon>().0;
        if taskbar.get().is_none()
            && let Some(desk) = BigIcon::of_small(hwnd)?
        {
            taskbar.get_or_init(|| desk);
        }
        if let Some(desk) = taskbar.get() {
            desk.give(hwnd);
        }
        let side = LogicalSize::new(SIDE, SIDE).to_physical::<u32>(window.scale_factor()?);
        let side = side.width.clamp(SIDE, 4 * SIDE);
        Ok(window.set_icon(Image::new_owned(draw(icon, side), side, side))?)
    }

    fn take_off<R: Runtime>(window: &Window<R>) -> tauri::Result<()> {
        let desk = window.app_handle().default_window_icon();
        desk.map_or(Ok(()), |icon| window.set_icon(icon.clone()))
    }

    /// `icon` as the RGBA of a square with sides of `side` pixels: a disc of its colour, with its number
    /// on it in black or white, whichever stands out.
    fn draw(icon: ChannelIcon, side: u32) -> Vec<u8> {
        let digit = icon.glyph.to_digit(10).and_then(|n| n.checked_sub(1));
        let digit = digit.and_then(|at| DIGITS.get(usize::try_from(at).ok()?));
        let strokes = digit.copied().unwrap_or_default();
        let (ink, paper) = (ink_on(icon.color).unit(), icon.color.unit());
        let half = f64::from(side) / 2.0;
        // The box of the digit is 0.6 of the disc high, in its middle.
        let unit = half * 1.2 / 14.0;
        let pen = (half / 9.0).max(0.85);
        let mut rgba = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let (x, y) = (f64::from(x) + 0.5 - half, f64::from(y) + 0.5 - half);
                let disc = covered(x.hypot(y) - half);
                let point = (x / unit + 5.0, y / unit + 7.0);
                let inked = covered(to_strokes(point, strokes) * unit - pen);
                let color = Srgb8::from_unit(mix(ink, paper, inked));
                rgba.extend([color.red, color.green, color.blue]);
                rgba.push(Srgb8::from_unit([disc; 3]).red);
            }
        }
        rgba
    }

    /// `part` of the colour `over` on the rest of `under`.
    fn mix(over: [f64; 3], under: [f64; 3], part: f64) -> [f64; 3] {
        let mut mixed = under;
        for (under, over) in mixed.iter_mut().zip(over) {
            *under += (over - *under) * part;
        }
        mixed
    }

    /// How much of a pixel a shape covers whose edge is `distance` pixels from the pixel's middle, less
    /// than none within the shape.
    fn covered(distance: f64) -> f64 {
        (0.5 - distance).clamp(0.0, 1.0)
    }

    /// How far `point` is from the nearest of `strokes`.
    fn to_strokes(point: (f64, f64), strokes: &[(f64, f64)]) -> f64 {
        let lines = strokes.iter().zip(strokes.iter().skip(1));
        lines.fold(f64::INFINITY, |nearest, (from, to)| {
            let (along, across) = (to.0 - from.0, to.1 - from.1);
            let (x, y) = (point.0 - from.0, point.1 - from.1);
            let part = (x * along + y * across) / (along * along + across * across);
            let part = part.clamp(0.0, 1.0);
            nearest.min((x - part * along).hypot(y - part * across))
        })
    }

    #[cfg(test)]
    mod tests {
        use std::collections::BTreeSet;

        use super::*;

        const SIDE: u32 = 24;

        fn drawn(color: Srgb8, glyph: char) -> Vec<[u8; 4]> {
            let rgba = draw(ChannelIcon { color, glyph }, SIDE);
            rgba.as_chunks().0.to_vec()
        }

        #[test]
        fn an_icon_is_a_disc_of_its_colour_with_its_number_in_what_stands_out() {
            for (paper, ink) in [
                ([255, 0, 0, 255], [0, 0, 0, 255]),
                ([0, 0, 255, 255], [255, 255, 255, 255]),
            ] {
                let [red, green, blue, _] = paper;
                let pixels = drawn(Srgb8 { red, green, blue }, '1');
                assert_eq!(pixels.len(), 24 * 24);
                assert_eq!(pixels[0][3], 0, "nothing in the corner");
                assert_eq!(pixels[12 * 24 + 2], paper);
                assert!(pixels.contains(&ink));
            }
        }

        #[test]
        fn each_number_looks_different_and_another_glyph_leaves_the_disc() {
            let icons: BTreeSet<_> = ('0'..='8').map(|n| drawn(Srgb8::WHITE, n)).collect();
            assert_eq!(icons.len(), 9);
            assert_eq!(drawn(Srgb8::WHITE, '0'), drawn(Srgb8::WHITE, '9'));
        }
    }
}
