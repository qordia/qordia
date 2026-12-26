# 0026: The agent gateway

- Status: accepted
- Date: 2026-12-25
- Milestone: AI4
- Changes: ADR 0024, whose last consequence left the hash of outside tools' descriptions to AI4

## Context

An agent needs a model, and often tools from outside the desk. Both want a credential. A key in a page
can be read by anything that runs in it, and a key in a program by whoever reads its files. Nobody
could then say which agent used it, or for what.

Model providers' SDKs and the MCP SDK take a `fetch` of the caller's choosing. So the runtime can stand
between an agent and what it calls without a protocol of its own.

## Decision

- **The gateway keeps credentials, checks an allowlist and writes a record, and nothing more.** It
  calls no model by itself, turns no API into another, and parses no reply beyond the token counts in
  a model's and whether an MCP server's has the answer, for their records.
- **The manifest names what the desk's agents may reach**, in `agents.endpoints`. Each has an id, a
  URL, a kind (`model` or `mcp`) and how the runtime signs in there: with a `key` from the keyring, a
  token that the `broker` mints for the user, or `none`. An agent lists the endpoints it may use.
- **The URL rule is the one the rest of the manifest has** (`inside`). A model's URL that ends in `/`
  covers what is below it, and any other covers itself. Either may take a query, as providers put
  options there. An MCP server is exactly one URL. No two endpoints overlap, so a request has one
  endpoint, one credential and one record.
- **A key belongs to a desk and an origin.** Its entry in the keyring has both in its name. The entries
  that audit sinks use are shared by every desk, and with those, a desk opened from a link could spend
  the user's key. `qordia key set` runs the runtime, which reads the key from its input and never shows
  it. A page cannot set or read one.
- **A `broker` endpoint's scopes are for the gateway alone.** No agent may have a scope of the same
  resource, as `getToken` would then hand it a token that the server takes. Nor may an endpoint use
  the state service's, with which an agent could read what every app keeps.
- **A desk loaded from the network reaches nothing on this computer.** An endpoint on a loopback host is
  left out of such a desk. Browsers keep web pages from the services that listen there, many of which
  trust whoever connects, and the gateway would be a way around that. The question before a desk opens
  from a link names the hosts its agents reach.
- **`gateway.fetch` takes the provider's own URL** and behaves as `fetch` does, but for two things. It
  never follows a redirect: a caller that asked for `manual` gets the 3xx, and what it requests next is
  checked again. And what the desk refuses comes back as a response, 403 or 429, not as a rejection.
  Providers' SDKs send a request again when `fetch` rejects, so somebody who denied a tool would be
  asked twice more.
- **The runtime chooses the headers that matter.** It drops credentials, cookies, `Origin`, what says
  that a request comes from elsewhere or is another one, and what belongs to the connection, whatever
  the caller sent. So a placeholder key goes nowhere, and nor does any header, or parameter of the URL,
  whose name has a word such as `key`, `token` or `secret`. To an MCP server it passes only the headers
  of the protocol.
- **The caller pulls the reply.** `gateway_send` answers with the status and headers, and each
  `gateway_read` with what has arrived since. The runtime reads at most one part ahead, 512 KiB, so a
  reply that nobody reads is not read from the network either. Tauri's channels have no such
  back-pressure, and the bridge disconnects a client whose queue is full, so a pushed stream could be
  lost. The commands are the same in a page and over the bridge. `cancel_tool` ends a request, as it
  does a call of a tool: either may wait for the user, or with a program that they have yet to let in.
- **What an agent leaves unread ends**, after ten minutes, as does a body that it began to write. A
  stream ends with the page that asked for it, with the user's session, and when they stop the agent. A
  locked desk goes on with one, as with the rest of its work, and begins none.
- **One bounded read of an MCP request.** The runtime reads the method, a tool's name and, for the
  person who approves, its first arguments. It keeps no MCP state. The bytes it read are the bytes it
  sends, so it refuses those that another parser could read differently: a key given twice, or one that
  differs from a key of the protocol only in case, a batch, a compressed body, a `charset` other than
  UTF-8, and headers that name another method or tool than the body does. A header that repeats an
  argument has to repeat one that is there. Which one it is for is in the tool's schema, so only the
  server can check that.
- **Only tools go through.** Resources, prompts and tasks are refused until something needs them, as is
  any method the runtime does not know. What MCP needs to connect and to list tools passes, unrecorded.
- **An outside tool is a tool like any other.** Its name starts with its endpoint's id, so no server
  can pass off a tool as another's, and the manifest gives its risk, not the server. AI2's approvals,
  limits and records hold for it. Its request counts as under way before the user is asked, so they
  allow nothing that there is no room for, and a yes to one that has ended sends nothing.
- **A call to a model is not approved.** It changes nothing on the desk, and an agent makes many of them.
  The manifest and `AllowedAgentEndpoints` say where the text may go.
- **The port reports back by id**, as the sign-in port does, rather than through callbacks, so the
  runtime answers with none of its locks held and an adapter with no threads can implement it.

## Consequences

- An agent works with its provider's own SDK, given `gateway.fetch` and a placeholder key.
- Desks loaded from a file that have the same `platform.id` share their keys, as they share their data.
  Neither can read a key, only spend it at its origin.
- A firm that serves its desk from the network cannot use a model on each computer. Policy could allow
  it, but no setting of policy loosens a desk so far.
- An app that brings its own key and calls a model itself is outside all of this, like any other
  traffic from a page. The desk's records say nothing of it.
- The runtime does not read replies, so it cannot tell when a server changes what a tool says of
  itself. AI5's MCP client, which does read them, keeps the hash that ADR 0024 left to this milestone.
- The MCP SDK gives up on a request after 60 seconds, as long as a person has to approve one. An agent
  should give calls that need approval longer.
- Requests signed with AWS Signature Version 4 are not supported. Bedrock takes keys too.
- A model that its provider names in the URL and not in the body, as Gemini does, is missing from the
  record.
