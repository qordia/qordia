//! Who sends a request to one of Qordia's own services, by the signature, issuer and audience of
//! their access token, and what the service answers when it refuses one.

use std::error::Error;
use std::fmt::Display;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Json;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use qordia_auth::{Bearer, Claims, Provider, TokenError};
use qordia_core::{Classify, Clock, ErrorCode, Limit, Timestamp, lock};
use qordia_runtime::{Fetch, to_platform_error};

use crate::token::verify;
use crate::{FETCH_TIMEOUT, HttpFetch, Network};

/// How long the provider's keys are used before they are fetched again, as it may have revoked one.
const KEYS: Duration = Duration::from_hours(1);

/// The same for when they do not do, as the provider may have a new one.
const NEW_KEYS: Duration = Duration::from_mins(1);

/// What access tokens must be, and the keys that sign them.
pub struct Access {
    issuer: String,
    audience: String,
    fetch: HttpFetch,
    clock: Arc<dyn Clock>,
    keys: Mutex<Keys>,
}

/// The provider's keys.
struct Keys {
    /// When they were last asked for.
    asked: Timestamp,
    /// A JWKS document, once it is there.
    document: Option<Arc<[u8]>>,
}

/// Why a request has no user.
#[derive(Debug, thiserror::Error)]
pub enum AccessError {
    /// It has no bearer token.
    #[error("the request has no access token")]
    NoToken,
    /// Its token is not one for this service.
    #[error(transparent)]
    Token(#[from] TokenError),
    /// Nothing can be checked yet.
    #[error("the sign-in provider's keys are not here yet")]
    NoKeys,
}

impl Classify for AccessError {
    fn code(&self) -> ErrorCode {
        match self {
            Self::NoToken | Self::Token(_) => ErrorCode::Unauthenticated,
            Self::NoKeys => ErrorCode::Unavailable,
        }
    }
}

impl Access {
    /// Tokens of `issuer` for `audience`.
    ///
    /// # Errors
    ///
    /// When the system cannot make an HTTP client, which gets the issuer's keys.
    pub fn new(
        issuer: String,
        audience: String,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            issuer,
            audience,
            fetch: HttpFetch::new(&Network::new(&[], &[])?, FETCH_TIMEOUT)?,
            clock,
            keys: Mutex::new(Keys {
                asked: Timestamp::EPOCH,
                document: None,
            }),
        })
    }

    /// The same with the provider's `keys`, a JWKS document, which it never asks for.
    #[cfg(any(test, feature = "fakes"))]
    pub(crate) fn with_keys(self, keys: &[u8]) -> Self {
        let keys = Mutex::new(Keys {
            asked: Timestamp::from_millis(u64::MAX),
            document: Some(keys.into()),
        });
        Self { keys, ..self }
    }

    /// The sign-in provider of every user.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// Who sent a request with `headers`, and all that their token says of them.
    ///
    /// # Errors
    ///
    /// [`AccessError`] when the request has no token for this service.
    pub async fn user(
        self: &Arc<Self>,
        headers: &HeaderMap,
    ) -> Result<(Bearer, Claims), AccessError> {
        let token = bearer(headers).ok_or(AccessError::NoToken)?;
        let claims = match verify(token, &self.keys(KEYS).await?) {
            Ok(claims) => claims,
            Err(_) => verify(token, &self.keys(NEW_KEYS).await?)?,
        };
        let bearer = claims.bearer(&self.issuer, &self.audience, self.clock.now())?;
        Ok((bearer, claims))
    }

    /// The provider's keys, fetched again if that was longer than `age` ago.
    async fn keys(self: &Arc<Self>, age: Duration) -> Result<Arc<[u8]>, AccessError> {
        if self.ask(age) {
            // A task of its own goes on when the client of this request does not.
            let _done = tokio::spawn(Arc::clone(self).renew_keys()).await;
        }
        let document = lock(&self.keys).document.clone();
        document.ok_or(AccessError::NoKeys)
    }

    /// Whether the caller should fetch the keys. Others go on with the old ones meanwhile, so bad
    /// tokens cannot flood the provider.
    fn ask(&self, age: Duration) -> bool {
        let now = self.clock.now();
        let mut keys = lock(&self.keys);
        let age = if keys.document.is_some() {
            age
        } else {
            NEW_KEYS
        };
        let ask = now.saturating_since(keys.asked) >= age;
        if ask {
            keys.asked = now;
        }
        ask
    }

    async fn renew_keys(self: Arc<Self>) {
        match self.fetch_keys().await {
            Ok(keys) => lock(&self.keys).document = Some(keys),
            Err(error) => tracing::warn!("no keys from the sign-in provider: {error}"),
        }
    }

    async fn fetch_keys(&self) -> Result<Arc<[u8]>, Box<dyn std::error::Error + Send + Sync>> {
        let max = Limit::ProviderBytes.max();
        let document = Provider::document(&self.issuer)?;
        let document = self.fetch.fetch(&document, max, None).await?.body;
        let provider = Provider::parse(&document, &self.issuer)?;
        let keys = self.fetch.fetch(&provider.keys, max, None).await?;
        Ok(keys.body.into())
    }
}

/// The bearer token in `headers`, if there is one.
#[must_use]
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    let token = headers.get(header::AUTHORIZATION)?;
    token.to_str().ok()?.strip_prefix("Bearer ")
}

/// The HTTP status of an error that is `code`.
#[must_use]
pub const fn status_of(code: ErrorCode) -> StatusCode {
    match code {
        ErrorCode::InvalidInput => StatusCode::BAD_REQUEST,
        ErrorCode::NotFound => StatusCode::NOT_FOUND,
        ErrorCode::PermissionDenied => StatusCode::FORBIDDEN,
        ErrorCode::Unauthenticated => StatusCode::UNAUTHORIZED,
        ErrorCode::LimitExceeded => StatusCode::PAYLOAD_TOO_LARGE,
        ErrorCode::Conflict => StatusCode::PRECONDITION_FAILED,
        ErrorCode::Timeout | ErrorCode::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// The answer to a request that failed with `error`, with `status`. What goes wrong in the service
/// goes to its log, as it may say more of it than users should know.
pub fn refused(error: &(impl Classify + Display), status: StatusCode) -> Response {
    let mut body = to_platform_error(error);
    if status.is_server_error() {
        tracing::error!(error = body.message, "a request failed");
        "the service has a problem".clone_into(&mut body.message);
    }
    let mut response = (status, Json(body)).into_response();
    if status == StatusCode::UNAUTHORIZED {
        let scheme = HeaderValue::from_static("Bearer");
        response
            .headers_mut()
            .insert(header::WWW_AUTHENTICATE, scheme);
    }
    response
}
