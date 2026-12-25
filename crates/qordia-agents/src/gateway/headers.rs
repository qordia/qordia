//! Which headers of an agent's request go on to an endpoint, and which of the reply come back.

use qordia_manifest::EndpointKind;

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

/// The words in the name of a header that signs in, which only the desk does.
const SIGNS_IN: [&str; 7] = [
    "apikey",
    "auth",
    "authorization",
    "cookie",
    "key",
    "secret",
    "token",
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
            !HELD_BACK.contains(&name)
                && !HELD_BACK_AS.iter().any(|start| name.starts_with(start))
                && !signs_in(name)
        }
        EndpointKind::Mcp => FOR_MCP.contains(&name) || name.starts_with("mcp-"),
    };
    goes_on && !name.contains(|c: char| c.is_ascii_uppercase())
}

/// Whether the header `name` signs in, going by its words. The key of a request that may be sent
/// twice does not.
fn signs_in(name: &str) -> bool {
    name != "idempotency-key" && name.split('-').any(|word| SIGNS_IN.contains(&word))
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
            "authorization",
            "cf-access-client-secret",
            "cookie",
            "ocp-apim-subscription-key",
            "proxy-connection",
            "sec-fetch-site",
            "x-amz-security-token",
            "x-forwarded-for",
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
    fn a_reply_comes_back_without_its_cookies() {
        assert!(passed_back("content-type") && passed_back("mcp-session-id"));
        assert!(!passed_back("set-cookie"));
    }
}
