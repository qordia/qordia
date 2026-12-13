//! The sign-in page: the runtime's own page, where the user signs in to the desk, or out.

use tauri::{AppHandle, Runtime, WebviewUrl};

use crate::desk;
use crate::environment::{OwnPage, raise_page};

/// The sign-in page's window label.
pub const SIGN_IN: &str = "sign-in";

/// Brings the sign-in page to the front, or opens it, titled with the desk's name.
pub(crate) fn raise<R: Runtime>(app: &AppHandle<R>) {
    let title = desk(app).map_or_else(String::new, |desk| desk.manifest().platform().name.clone());
    let page = OwnPage {
        label: SIGN_IN,
        url: WebviewUrl::App("index.html".into()),
        title,
        size: (420.0, 520.0),
    };
    raise_page(app, page);
}
