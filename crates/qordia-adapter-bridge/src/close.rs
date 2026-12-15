//! Why the bridge refuses a program or ends its connection: an error code, with the HTTP status
//! nearest it for a refused upgrade, and 4000 plus that status as the WebSocket close code, in the
//! range RFC 6455 leaves to applications.

use qordia_core::ErrorCode;
use qordia_types::PlatformError;

/// The most bytes a close frame's reason holds (RFC 6455, 5.5).
const REASON_BYTES: usize = 123;

/// Why the bridge refuses a program or ends its connection.
#[derive(Clone, Debug)]
pub(crate) struct Close {
    /// What kind of error it is.
    pub(crate) error_code: ErrorCode,
    /// Why, cut to fit a close frame.
    pub(crate) reason: String,
}

impl Close {
    /// For `error_code`, because of `reason`.
    pub(crate) fn new(error_code: ErrorCode, reason: &str) -> Self {
        Self {
            error_code,
            reason: fit(reason),
        }
    }

    /// Because of `error`.
    pub(crate) fn of(error: &PlatformError) -> Self {
        Self::new(error.code, &error.message)
    }

    /// The HTTP status nearest its error.
    pub(crate) const fn status(&self) -> u16 {
        match self.error_code {
            ErrorCode::InvalidInput => 400,
            ErrorCode::Unauthenticated => 401,
            ErrorCode::PermissionDenied => 403,
            ErrorCode::NotFound => 404,
            ErrorCode::Timeout => 408,
            ErrorCode::Conflict => 409,
            ErrorCode::LimitExceeded => 429,
            ErrorCode::Unavailable => 503,
            ErrorCode::Internal => 500,
        }
    }

    /// Its WebSocket close code.
    pub(crate) const fn code(&self) -> u16 {
        self.status().saturating_add(4000)
    }
}

/// `reason`, cut at a character boundary to fit a close frame.
fn fit(reason: &str) -> String {
    let mut end = reason.len().min(REASON_BYTES);
    while !reason.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    reason.get(..end).unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_has_a_status_and_a_close_code_and_a_reason_that_fits() {
        let refused = Close::new(ErrorCode::Unauthenticated, "no such secret");
        assert_eq!((refused.status(), refused.code()), (401, 4401));
        assert_eq!(refused.reason, "no such secret");
        assert_eq!(Close::new(ErrorCode::LimitExceeded, "").code(), 4429);
        assert_eq!(Close::new(ErrorCode::Internal, "").code(), 4500);
        let long = Close::new(ErrorCode::InvalidInput, &"é".repeat(100));
        assert!(long.reason.len() <= REASON_BYTES);
        assert_eq!(long.reason.chars().count(), 61);
    }
}
