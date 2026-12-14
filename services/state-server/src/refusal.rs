//! Requests that fail.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use qordia_adapter_http::{AccessError, refused, status_of};
use qordia_core::{Classify, CoreError, ErrorCode};
use qordia_workspace::StoreError;

/// Why a request failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Refusal {
    #[error(transparent)]
    Access(#[from] AccessError),
    #[error("there is no such place")]
    NoPlace,
    #[error("the URL is malformed: {0}")]
    Url(String),
    #[error("the user has too many streams of changes open: {0}")]
    Streams(CoreError),
    #[error("the body is no document: {0}")]
    Body(String),
    #[error("the body is too long")]
    TooLong,
    #[error("there is no such document")]
    NotFound,
    #[error(
        "the request needs an `If-Match` with an ETag, or `If-None-Match: *` for a new document"
    )]
    Unconditional,
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl Classify for Refusal {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Access(error) => error.code(),
            Self::NoPlace | Self::Url(_) | Self::Body(_) | Self::Unconditional => {
                ErrorCode::InvalidInput
            }
            Self::TooLong | Self::Streams(_) => ErrorCode::LimitExceeded,
            Self::NotFound => ErrorCode::NotFound,
            Self::Store(error) => error.code(),
        }
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Unconditional => StatusCode::PRECONDITION_REQUIRED,
            Self::Streams(_) => StatusCode::TOO_MANY_REQUESTS,
            _ => status_of(self.code()),
        };
        refused(&self, status)
    }
}
