//! Who signed a program's file, by its Authenticode signature.

use core::ffi::c_void;
use core::ptr;
use std::fs::File;
use std::os::windows::io::AsRawHandle;

use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Security::Cryptography::{
    CERT_NAME_ATTR_TYPE, CertGetNameStringW, szOID_COMMON_NAME,
};
use windows_sys::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_DISABLE_MD2_MD4,
    WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT, WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE, WTHelperGetProvCertFromChain,
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
};

use crate::wide::{bytes_of, wide};

/// The longest name read, in UTF-16 units, with its NUL.
const LONGEST: usize = 512;

/// The common name in the certificate that signed `file`, at `path`, if Windows trusts the signature.
pub(crate) fn signer(file: &File, path: &str) -> Option<String> {
    let path = wide(path)?;
    let mut subject = WINTRUST_FILE_INFO {
        cbStruct: bytes_of::<WINTRUST_FILE_INFO>(),
        pcwszFilePath: path.as_ptr(),
        hFile: file.as_raw_handle(),
        pgKnownSubject: ptr::null_mut(),
    };
    let mut asked = WINTRUST_DATA {
        cbStruct: bytes_of::<WINTRUST_DATA>(),
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 {
            pFile: &raw mut subject,
        },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL
            | WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT
            | WTD_DISABLE_MD2_MD4,
        ..WINTRUST_DATA::default()
    };
    let trusted = ask(&mut asked) == 0;
    let name = trusted.then(|| common_name(asked.hWVTStateData)).flatten();
    asked.dwStateAction = WTD_STATEACTION_CLOSE;
    ask(&mut asked);
    name
}

/// Has Windows do what `asked` says, whose file and path live until this returns.
#[allow(unsafe_code)]
fn ask(asked: &mut WINTRUST_DATA) -> i32 {
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let nobody = INVALID_HANDLE_VALUE;
    // SAFETY: `asked` names its own size, and a file and a path that its owner, the caller, still has.
    // Windows keeps what it finds behind `hWVTStateData` until it is asked to close it, as the caller does.
    unsafe {
        WinVerifyTrust(
            nobody,
            &raw mut action,
            ptr::from_mut(asked).cast::<c_void>(),
        )
    }
}

/// The common name in the certificate of the first signer in `state`, which Windows has just verified.
#[allow(unsafe_code)]
fn common_name(state: HANDLE) -> Option<String> {
    let mut name = [0_u16; LONGEST];
    let room = u32::try_from(name.len()).unwrap_or(0);
    // SAFETY: `state` is open until the caller closes it, after this returns, and what each call gives is
    // a part of it, or null, which each is checked for before it is used. The name's kind is a string
    // that ends in a NUL. The last call writes at most `room` units to `name`, which has that many.
    let length = unsafe {
        let found = WTHelperProvDataFromStateData(state);
        if found.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(found, 0, 0, 0);
        if signer.is_null() {
            return None;
        }
        let certificate = WTHelperGetProvCertFromChain(signer, 0);
        if certificate.is_null() || (*certificate).pCert.is_null() {
            return None;
        }
        let kind = szOID_COMMON_NAME.cast::<c_void>();
        let certificate = (*certificate).pCert;
        CertGetNameStringW(
            certificate,
            CERT_NAME_ATTR_TYPE,
            0,
            kind,
            name.as_mut_ptr(),
            room,
        )
    };
    // Its length counts the NUL. A name that did not fit is cut, and is nobody's.
    let length = usize::try_from(length).ok()?.checked_sub(1)?;
    let whole = length > 0 && length + 1 < LONGEST;
    let name = name.get(..length).filter(|_| whole)?;
    String::from_utf16(name).ok()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::held::HeldFile;

    /// Node.js, which the tests of this repository need, is signed.
    #[test]
    fn a_signature_names_its_signer_until_a_byte_changes() {
        let node = std::env::var("ProgramFiles").unwrap() + r"\nodejs\node.exe";
        let node = Path::new(&node);
        if !node.exists() {
            return;
        }
        let signer = HeldFile::open(node).unwrap().signer();
        assert_eq!(signer.as_deref(), Some("OpenJS Foundation"));

        let mut bytes = std::fs::read(node).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        let folder = tempfile::tempdir().unwrap();
        let changed = folder.path().join("node.exe");
        std::fs::write(&changed, bytes).unwrap();
        assert_eq!(HeldFile::open(&changed).unwrap().signer(), None);
    }
}
