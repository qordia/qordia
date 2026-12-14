//! Requests that fail.

use axum::response::{IntoResponse, Response};
use qordia_adapter_http::{AccessError, refused, status_of};
use qordia_audit::FleetError;
use qordia_core::{Classify, ErrorCode, Limit};

/// Why a request failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Refusal {
    #[error(transparent)]
    Access(#[from] AccessError),
    #[error("there is nothing here")]
    NotFound,
    #[error("only an admin of the desk may see its fleet")]
    NotAdmin,
    #[error("the request needs the token for telemetry")]
    NoIngestToken,
    #[error("the body is longer than {} bytes, or cannot be read", Limit::MetricsBytes.max())]
    TooLong,
    #[error("the body is not metrics in OTLP protobuf: {0}")]
    Body(String),
    /// What IT has to put right.
    #[error("{0}")]
    Broken(String),
    #[error(transparent)]
    Fleet(#[from] FleetError),
}

impl Classify for Refusal {
    fn code(&self) -> ErrorCode {
        match self {
            Self::Access(error) => error.code(),
            Self::NotFound => ErrorCode::NotFound,
            Self::NotAdmin => ErrorCode::PermissionDenied,
            Self::NoIngestToken => ErrorCode::Unauthenticated,
            Self::TooLong => ErrorCode::LimitExceeded,
            Self::Body(_) => ErrorCode::InvalidInput,
            Self::Broken(_) | Self::Fleet(_) => ErrorCode::Unavailable,
        }
    }
}

impl IntoResponse for Refusal {
    fn into_response(self) -> Response {
        refused(&self, status_of(self.code()))
    }
}
