//! What of an agent's request goes on to an endpoint, and which headers of the reply come back.

use qordia_manifest::EndpointKind;
use url::Url;

/// Those that never go on: what says where a request comes from or that it is another request, and
/// what the desk's own HTTP client writes.
const HELD_BACK: [&str; 19] = [
    "accept-encoding",
    "connection",
    "content-length",
    "expect",
    "forwarded",
    "host",
    "keep-alive",
    "origin",
    "referer",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
    "user-agent",
    "via",
    "x-http-method-override",
    "x-original-url",
    "x-real-ip",
    "x-rewrite-url",
];

/// How the names of others that never go on start.
const HELD_BACK_AS: [&str; 3] = ["proxy-", "sec-", "x-forwarded-"];

/// The words in the name of a header, or of a URL's parameter, that signs in, which only the desk does.
const SIGNS_IN: [&str; 12] = [
    "apikey",
    "auth",
    "authorization",
    "cookie",
    "credential",
    "jwt",
    "key",
    "password",
    "secret",
    "sig",
    "signature",
    "token",
];

/// Names with such a word that sign nothing in: the key of a request that may be sent twice, and where a
/// list goes on.
const NO_CREDENTIAL: [&str; 6] = [
    "continuation-token",
    "idempotency-key",
    "next-page-token",
    "next-token",
    "page-token",
    "pagination-token",
];

/// Those that go on to an MCP server, beside `mcp-*`: what its protocol and tracing need.
const FOR_MCP: [&str; 6] = [
    "accept",
    "baggage",
    "content-type",
    "last-event-id",
    "traceparent",
    "tracestate",
];

/// Whether a request's header `name` goes on to an endpoint of `kind`. One that is not in lower case, as
/// `fetch` gives them all, does not: a server takes it for the same as one that is.
pub(crate) fn passed_on(kind: EndpointKind, name: &str) -> bool {
    let goes_on = match kind {
        EndpointKind::Model => {
            // A server may take `x_api_key` for `x-api-key`.
            let name = &*in_words(name);
            !HELD_BACK.contains(&name)
                && !HELD_BACK_AS.iter().any(|start| name.starts_with(start))
                && !signs_in(name)
        }
        EndpointKind::Mcp => FOR_MCP.contains(&name) || name.starts_with("mcp-"),
    };
    goes_on && !name.contains(|c: char| c.is_ascii_uppercase())
}

/// Whether the header `name` signs in, going by its words.
fn signs_in(name: &str) -> bool {
    !NO_CREDENTIAL.contains(&name) && name.split('-').any(|word| SIGNS_IN.contains(&word))
}

/// `name` with its words as most headers have them: `api-key` for `apiKey` and `API_KEY`.
fn in_words(name: &str) -> String {
    let mut words = String::with_capacity(name.len());
    let mut after_lower = false;
    for c in name.chars() {
        if after_lower && c.is_ascii_uppercase() {
            words.push('-');
        }
        after_lower = c.is_ascii_lowercase();
        words.push(if c.is_alphanumeric() {
            c.to_ascii_lowercase()
        } else {
            '-'
        });
    }
    words
}

/// Takes out of `url` what signs in there: with a key of its own, a page could send what it reads to
/// somebody else's account.
pub(crate) fn sign_out(url: &mut Url) {
    let (signs, kept): (Vec<_>, Vec<_>) = url
        .query_pairs()
        .into_owned()
        .partition(|(name, _)| signs_in(&in_words(name)));
    if signs.is_empty() {
        return;
    }
    url.set_query(None);
    if !kept.is_empty() {
        url.query_pairs_mut().extend_pairs(kept);
    }
}

/// Whether a reply's header `name`, in lower case, comes back to the agent: any but one that signs in.
#[must_use]
pub fn passed_back(name: &str) -> bool {
    !matches!(name, "set-cookie" | "set-cookie2")
}

#[cfg(test)]
mod tests {
    use qordia_manifest::KeyHeader;

    use super::*;

    #[test]
    fn a_model_gets_what_its_sdk_sends_but_no_credential() {
        let passes = |name: &str| passed_on(EndpointKind::Model, name);
        for name in [
            "content-type",
            "anthropic-version",
            "anthropic-beta",
            "idempotency-key",
            "openai-project",
            "x-stainless-lang",
        ] {
            assert!(passes(name), "{name}");
        }
        let keys = [
            KeyHeader::ApiKey,
            KeyHeader::XApiKey,
            KeyHeader::XGoogApiKey,
        ];
        for name in keys.map(|key| key.to_string()) {
            assert!(!passes(&name), "{name}");
        }
        for name in HELD_BACK.into_iter().chain([
            "Content-Type",
            "api_key",
            "authorization",
            "cf-access-client-secret",
            "cookie",
            "ocp-apim-subscription-key",
            "proxy-connection",
            "sec-fetch-site",
            "x-amz-security-token",
            "x-forwarded-for",
            "x_forwarded_for",
        ]) {
            assert!(!passes(name), "{name}");
        }
    }

    #[test]
    fn an_mcp_server_gets_only_what_its_protocol_needs() {
        let passes = |name| passed_on(EndpointKind::Mcp, name);
        for name in [
            "accept",
            "mcp-session-id",
            "mcp-param-region",
            "traceparent",
        ] {
            assert!(passes(name), "{name}");
        }
        for name in HELD_BACK
            .into_iter()
            .chain(["authorization", "content-encoding", "mcp-Name"])
        {
            assert!(!passes(name), "{name}");
        }
    }

    #[test]
    fn a_url_goes_on_without_a_key() {
        for (url, goes) in [
            ("?alt=sse&key=mine&beta=a%20b", "?alt=sse&beta=a+b"),
            ("?API-Key=mine&apiKey=mine&X-Api-Key=mine", ""),
            ("?k%65y=mine&api_key=1&access_token=2", ""),
            ("?subscription-key=mine&api-version=1", "?api-version=1"),
            (
                "?X-Amz-Credential=mine&X-Amz-Signature=1&X-Amz-Date=2",
                "?X-Amz-Date=2",
            ),
            ("?sv=1&sig=mine", "?sv=1"),
            ("?pageToken=2&beta=a%20b", "?pageToken=2&beta=a%20b"),
            ("?nextToken=2", "?nextToken=2"),
        ] {
            let at = |query| Url::parse(&format!("https://api.example/v1/{query}")).unwrap();
            let mut signed_out = at(url);
            sign_out(&mut signed_out);
            assert_eq!(signed_out, at(goes));
        }
    }

    #[test]
    fn a_reply_comes_back_without_its_cookies() {
        assert!(passed_back("content-type") && passed_back("mcp-session-id"));
        assert!(!passed_back("set-cookie"));
    }
}
