//! The one rule for whether a URL is inside a place: a folder, or one URL. The manifest keeps its
//! files inside its own folder by it, and policy allows desks, modules and state services by it.
//! And the one rule each for a URL that has a user, for one on this computer, for one of a file on it,
//! and for a part of a path inside a package or a bundle.

use core::net::IpAddr;

use qordia_core::Limit;
use url::{Host, Position, Url};

/// Whether `url` is `place` or inside it: the same scheme, user, host and port, and either the
/// same path with no query, or, when `place` ends in `/`, a path in its folder or below it.
///
/// Case matters, as some file systems tell it apart, except in a Windows drive letter. A path
/// with an encoded or back slash below the folder is never inside it, as a file system or a server
/// may read it as a step up. The folder's own path may have one, as some servers name folders so,
/// such as GitLab's `acme%2Fdesks`: whoever chose the place chose that.
#[must_use]
pub fn inside(place: &Url, url: &Url) -> bool {
    if place[..Position::BeforePath] != url[..Position::BeforePath] {
        return false;
    }
    let file = url.scheme() == "file";
    let ((want_drive, want), (have_drive, have)) =
        (drive(place.path(), file), drive(url.path(), file));
    if want_drive != have_drive {
        return false;
    }
    if want.ends_with('/') {
        have.strip_prefix(want)
            .is_some_and(|below| !hides_separator(below))
    } else {
        have == want && url.query().is_none()
    }
}

/// Whether `url` is on this computer, by any name or address that always means it.
#[must_use]
pub fn is_this_computer(url: &Url) -> bool {
    let address: IpAddr = match url.host() {
        Some(Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            return name == "localhost" || name.ends_with(".localhost");
        }
        Some(Host::Ipv4(address)) => address.into(),
        Some(Host::Ipv6(address)) => address.to_canonical(),
        None => return false,
    };
    address.is_loopback() || address.is_unspecified()
}

/// Whether `url` is of a file on this computer: a share's names its server, and is on the network.
#[must_use]
pub fn is_file_here(url: &Url) -> bool {
    url.scheme() == "file" && url.host().is_none()
}

/// Whether `url` has a user or a password, which belong in the computer's credential store.
#[must_use]
pub fn has_user(url: &Url) -> bool {
    !url.username().is_empty() || url.password().is_some()
}

/// Whether `path` has an encoded or back slash, which a file system or a server may read as a step
/// up a folder.
#[must_use]
pub fn hides_separator(path: &str) -> bool {
    let encoded = |w: &[u8]| matches!(w, [b'%', b'2', b'f' | b'F'] | [b'%', b'5', b'c' | b'C']);
    path.contains('\\') || path.as_bytes().windows(3).any(encoded)
}

/// Whether `path`, from a package's folder with `/` between its parts, names a file in it: each
/// part a plain name (see [`is_plain_name`]), and at most [`Limit::BundlePathBytes`] bytes.
#[must_use]
pub fn is_plain_path(path: &str) -> bool {
    Limit::BundlePathBytes.check(path.len()).is_ok() && path.split('/').all(is_plain_name)
}

/// Whether `name`, a part of a path in a bundle or a module, names a file or folder plainly on
/// every system: not empty; no separator, drive, wildcard or control character; not ending in a
/// dot, as `.` and `..` do, or in a space, which Windows drops; and not a device of Windows, such
/// as `con.js` or `com1`.
#[must_use]
pub fn is_plain_name(name: &str) -> bool {
    let odd = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
    let stem = name.split('.').next().unwrap_or(name);
    !name.is_empty() && !name.ends_with(['.', ' ']) && !name.chars().any(odd) && !is_device(stem)
}

/// Whether `stem`, a name up to its first dot, names a device of Windows.
fn is_device(stem: &str) -> bool {
    let stem = stem.trim_end().to_ascii_lowercase();
    let port = stem
        .strip_prefix("com")
        .or_else(|| stem.strip_prefix("lpt"));
    let mut number = port.unwrap_or_default().chars();
    let is_port = matches!((number.next(), number.next()),
        (Some(digit), None) if digit.is_ascii_digit() || "¹²³".contains(digit));
    is_port
        || matches!(
            stem.as_str(),
            "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
        )
}

/// A `file:` path's drive letter on Windows, in upper case, and the rest of the path. Elsewhere,
/// `/c:` is a folder like any other.
fn drive(path: &str, file: bool) -> (Option<u8>, &str) {
    match path.as_bytes() {
        [b'/', letter, b':', ..] if file && cfg!(windows) && letter.is_ascii_alphabetic() => (
            Some(letter.to_ascii_uppercase()),
            path.get(3..).unwrap_or_default(),
        ),
        _ => (None, path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allows(place: &str, url: &str) -> bool {
        inside(&Url::parse(place).unwrap(), &Url::parse(url).unwrap())
    }

    #[test]
    fn this_computer_is_known_by_any_name() {
        let is_here = |host: &str| {
            let url = Url::parse(&format!("https://{host}:8443/v1/")).unwrap();
            is_this_computer(&url)
        };
        for host in [
            "localhost",
            "LOCALHOST.",
            "ollama.localhost",
            "127.0.0.1",
            "127.1",
            "2130706433",
            "127.9.9.9",
            "0.0.0.0",
            "[::1]",
            "[::]",
            "[::ffff:127.0.0.1]",
        ] {
            assert!(is_here(host), "{host}");
        }
        for host in [
            "api.anthropic.com",
            "localhost.example",
            "notlocalhost",
            "10.0.0.1",
            "[fe80::1]",
        ] {
            assert!(!is_here(host), "{host}");
        }
    }

    #[test]
    fn names_like_devices_are_plain_unless_they_are_one() {
        for name in [
            "con1.js",
            "comma.js",
            "com10",
            "lpt",
            "x.con",
            "a. b",
            "my file.json",
        ] {
            assert!(is_plain_name(name), "{name}");
        }
        for name in [
            "aux",
            "Nul.txt",
            "com0",
            "LPT9.js",
            "com\u{b3}",
            "con .js",
            "CONIN$",
        ] {
            assert!(!is_plain_name(name), "{name}");
        }
    }

    #[test]
    fn a_folder_holds_what_is_inside_it_and_nothing_beside_it() {
        let folder = "https://desks.acme.example/trading/";
        for held in [
            "https://desks.acme.example/trading/qordia.json",
            "https://desks.acme.example/trading/fx/qordia.json?v=2",
            "https://desks.acme.example:443/trading/qordia.json",
        ] {
            assert!(allows(folder, held), "{held}");
        }
        for other in [
            "https://desks.acme.example/trading-evil/qordia.json",
            "https://desks.acme.example/qordia.json",
            "https://desks.acme.example.evil.example/trading/qordia.json",
            "https://user@desks.acme.example/trading/qordia.json",
            "https://desks.acme.example:8443/trading/qordia.json",
            "http://desks.acme.example/trading/qordia.json",
        ] {
            assert!(!allows(folder, other), "{other}");
        }
        assert!(allows("https://a.example", "https://a.example/a/b"));
    }

    #[test]
    fn any_other_url_holds_only_itself() {
        let file = "https://desks.acme.example/qordia.json";
        assert!(allows(file, file));
        assert!(allows(file, "https://desks.acme.example/qordia.json#top"));
        assert!(!allows(file, "https://desks.acme.example/qordia.json?v=2"));
        assert!(!allows(file, "https://desks.acme.example/qordia.json/x"));
    }

    #[test]
    fn a_hidden_step_up_is_never_inside() {
        let folder = "file:///C:/Program%20Files/Acme/Desks/";
        for sneaky in [
            "file:///C:/Program%20Files/Acme/Desks/..%5C..%5Cevil/qordia.json",
            "file:///C:/Program%20Files/Acme/Desks/..%2f..%2Fevil/qordia.json",
            // The URL parser takes these steps itself.
            r"file:///C:/Program%20Files/Acme/Desks/..\..\evil/qordia.json",
            "file:///C:/Program%20Files/Acme/Desks/%2e%2e/evil/qordia.json",
        ] {
            assert!(!allows(folder, sneaky), "{sneaky}");
        }
        assert!(allows(
            folder,
            "file:///C:/Program%20Files/Acme/Desks/fx/qordia.json"
        ));
        let named = "https://git.example/api/v4/projects/acme%2Fdesks/raw/";
        assert!(allows(named, &format!("{named}blotter/index.html")));
        assert!(!allows(named, &format!("{named}..%2F..%2Fevil/index.html")));
    }

    #[test]
    fn only_a_drive_letter_matches_in_either_case() {
        let windows = cfg!(windows);
        assert_eq!(
            allows("file:///C:/Desks/", "file:///c:/Desks/fx.json"),
            windows
        );
        assert!(!allows("file:///C:/Desks/", "file:///C:/desks/fx.json"));
        assert!(!allows("file:///C:/Desks/", "file:///D:/Desks/fx.json"));
        assert!(!allows("https://a.example/C:/", "https://a.example/c:/x"));
    }
}
