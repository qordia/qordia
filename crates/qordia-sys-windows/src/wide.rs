//! UTF-16 strings to and from the system, and the sizes it is told.

use windows_sys::Win32::Foundation::GlobalFree;

/// The longest string the system hands back that is read, in UTF-16 units.
const MOST_UNITS: usize = 1 << 16;

/// The size of `T` in bytes, as the system's structures name their own.
pub(crate) fn bytes_of<T>() -> u32 {
    u32::try_from(size_of::<T>()).unwrap_or(u32::MAX)
}

/// `text` with a NUL after it, or `None` when it holds one already.
pub(crate) fn wide(text: &str) -> Option<Vec<u16>> {
    if text.contains('\0') {
        return None;
    }
    Some(text.encode_utf16().chain([0]).collect())
}

/// The string at `pointer`, which the system made with `GlobalAlloc` for us to free, and frees
/// it. `None` when the pointer is null, or the string is longer than [`MOST_UNITS`].
pub(crate) fn take_global(pointer: *mut u16) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    let text = read(pointer);
    free(pointer);
    text
}

#[allow(unsafe_code)]
fn read(pointer: *mut u16) -> Option<String> {
    let mut length = 0;
    while length < MOST_UNITS {
        // SAFETY: the system wrote a NUL-terminated string at `pointer`, and no unit past its NUL
        // is read, as the loop stops there.
        if unsafe { *pointer.add(length) } == 0 {
            // SAFETY: the `length` units before the NUL are part of that string.
            let units = unsafe { core::slice::from_raw_parts(pointer, length) };
            return Some(String::from_utf16_lossy(units));
        }
        length += 1;
    }
    None
}

#[allow(unsafe_code)]
fn free(pointer: *mut u16) {
    // SAFETY: the system allocated `pointer` with `GlobalAlloc` for the caller to free, and it is
    // freed once, here, after the last read.
    unsafe { GlobalFree(pointer.cast()) };
}

#[cfg(test)]
mod tests {
    use core::ptr;

    use windows_sys::Win32::Globalization::WideCharToMultiByte;

    use super::*;

    #[test]
    fn a_string_ends_with_one_nul_and_holds_none() {
        assert_eq!(wide("ab"), Some(vec![97, 98, 0]));
        assert_eq!(wide("a\0b"), None);
    }

    #[test]
    fn no_string_is_none() {
        assert_eq!(take_global(core::ptr::null_mut()), None);
    }

    /// What Windows gives a program for `c` that reads its arguments in the ANSI code page `page`.
    #[allow(unsafe_code)]
    fn ansi(page: u32, c: u16) -> Vec<u8> {
        let mut bytes = [0; 8];
        let room = i32::try_from(bytes.len()).unwrap();
        // SAFETY: one unit is read from `c`, and at most `room` bytes are written to `bytes`. The two
        // nulls ask for the page's own sign for what it lacks.
        let count = unsafe {
            let (into, none) = (bytes.as_mut_ptr(), ptr::null());
            WideCharToMultiByte(page, 0, &raw const c, 1, into, room, none, ptr::null_mut())
        };
        bytes[..usize::try_from(count).unwrap()].to_vec()
    }

    /// Windows uses these as the ANSI code page, beside UTF-8, which changes nothing.
    const PAGES: [u32; 14] = [
        874, 932, 936, 949, 950, 1250, 1251, 1252, 1253, 1254, 1255, 1256, 1257, 1258,
    ];

    /// The runtime refuses these in what a context gives a native app as an argument.
    #[test]
    fn the_listed_characters_are_those_that_windows_turns_into_one_that_matters_in_arguments() {
        let matters = |byte: u8| byte.is_ascii_control() || br#""\-/@"#.contains(&byte);
        let turns = |c: &u16| {
            let mut of_pages = PAGES.iter().map(|&page| ansi(page, *c));
            of_pages.any(|bytes| matches!(bytes[..], [byte] if matters(byte)))
        };
        // Below are ASCII and the control characters, and a surrogate is no character.
        let all = (0xa0..0xd800).chain(0xe000..=0xffff).filter(turns);
        let found: Vec<String> = all.map(|c| format!("{c:04X}")).collect();
        let listed = include_str!("../../qordia-manifest/src/ansi.txt");
        assert_eq!(found, listed.lines().collect::<Vec<_>>());
    }
}
