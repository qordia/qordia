//! A sign-in provider and users of it, for tests of Qordia's own services.

use std::collections::BTreeMap;
use std::sync::Arc;

use qordia_core::{Clock, Timestamp};
use serde::Deserialize;
use serde_json::Value;

use crate::{Access, FETCH_TIMEOUT, HttpFetch, Network};

/// Who signed the tokens of [`signed`].
pub const ISSUER: &str = "https://login.acme.example";

/// When they were made. They last an hour.
pub const MADE: Timestamp = Timestamp::from_millis(1_796_385_600_000);

/// Keys of a provider and tokens it signed, in their three parts, made with Node.js. Nobody has the
/// private key.
#[derive(Deserialize)]
struct Signed {
    keys: Value,
    tokens: BTreeMap<String, [String; 3]>,
}

/// What lets in the tokens of [`ISSUER`] for the audience `state`, without asking it for its keys,
/// and tokens by the names of their users, or of what is wrong with them.
///
/// # Errors
///
/// When the system cannot make an HTTP client.
pub fn signed(
    clock: Arc<dyn Clock>,
) -> Result<(Access, BTreeMap<String, String>), Box<dyn std::error::Error>> {
    let signed = include_str!("../tests/fixtures/access-tokens.json");
    let Signed { keys, tokens } = serde_json::from_str(signed)?;
    let fetch = HttpFetch::new(&Network::new(&[], &[])?, FETCH_TIMEOUT)?;
    let access = Access::new(ISSUER.to_owned(), "state".to_owned(), fetch, clock);
    let access = access.with_keys(keys.to_string().as_bytes());
    let tokens = tokens.into_iter();
    let tokens = tokens.map(|(name, parts)| (name, parts.join(".")));
    Ok((access, tokens.collect()))
}
