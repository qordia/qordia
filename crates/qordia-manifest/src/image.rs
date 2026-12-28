//! The images that a desk and its modules give for the dock.

use url::Url;

use crate::error::{Issue, Issues};
use crate::location::Base;

/// The image at `raw`, found at `path`: a `file:` URL in the folder of `base`, or a network URL, of a
/// type that [`image_type`] knows. Reports any other.
pub fn image(raw: &str, path: &str, base: &Base, issues: &mut Issues) -> Option<Url> {
    let url = issues.keep(base.resolve(raw, path))?;
    if image_type(&url).is_none() {
        let problem = format!("`{url}` is not an SVG, PNG, WebP or ICO image");
        let fix = "use a file ending in .svg, .png, .webp or .ico";
        issues.push(Issue::new(path, problem, fix));
        return None;
    }
    Some(url)
}

/// The media type of the image at `url`, by the extension of its path.
#[must_use]
pub fn image_type(url: &Url) -> Option<&'static str> {
    const TYPES: [(&str, &str); 4] = [
        ("svg", "image/svg+xml"),
        ("png", "image/png"),
        ("webp", "image/webp"),
        ("ico", "image/x-icon"),
    ];
    let (_, extension) = url.path().rsplit_once('.')?;
    let known = TYPES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(extension));
    known.map(|(_, media)| *media)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_known_by_its_extension() {
        let of = |raw: &str| image_type(&Url::parse(raw).unwrap());
        assert_eq!(of("https://x.example/a/Icon.PNG"), Some("image/png"));
        assert_eq!(of("https://x.example/a.svg?v=1"), Some("image/svg+xml"));
        assert_eq!(of("file:///C:/m/icon"), None);
    }
}
