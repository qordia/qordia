//! What a failed system call reports.

use core::fmt;

use windows_sys::Win32::Foundation::E_ABORT;
use winsafe::co;

/// A system call that failed, and the code it gave: a Win32 error or an `HRESULT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SysError {
    /// The call that failed.
    pub call: &'static str,
    /// Its code.
    pub code: u32,
}

impl SysError {
    /// The error `call` has just left on this thread.
    pub(crate) fn last(call: &'static str) -> Self {
        let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        Self {
            call,
            code: code.cast_unsigned(),
        }
    }

    /// `call` was not made, as an argument it would take holds a NUL.
    pub(crate) const fn nul(call: &'static str) -> Self {
        /// `ERROR_INVALID_PARAMETER`.
        const INVALID_PARAMETER: u32 = 87;
        Self {
            call,
            code: INVALID_PARAMETER,
        }
    }
}

impl fmt::Display for SysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} failed with {:#x}", self.call, self.code)
    }
}

impl std::error::Error for SysError {}

/// What `call` left, if it gave no truth.
pub(crate) fn done(gave: i32, call: &'static str) -> Result<(), SysError> {
    if gave == 0 {
        return Err(SysError::last(call));
    }
    Ok(())
}

/// What to report when winsafe's `call` fails.
pub(crate) fn refused(call: &'static str) -> impl FnOnce(co::ERROR) -> SysError {
    move |error| SysError {
        call,
        code: error.raw(),
    }
}

/// What to report when WebView2's `call` fails.
pub(crate) fn failed<E: Into<webview2_com::Error>>(
    call: &'static str,
) -> impl FnOnce(E) -> SysError {
    move |error| SysError {
        call,
        code: code(&error.into()),
    }
}

/// The `HRESULT` of `error`, or `E_ABORT` when the thread was told to quit before WebView2
/// answered.
fn code(error: &webview2_com::Error) -> u32 {
    match error {
        webview2_com::Error::WindowsError(error) => error.code().0.cast_unsigned(),
        _ => E_ABORT.cast_unsigned(),
    }
}
