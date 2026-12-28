import {
  type Connection,
  type ErrorCode,
  type GatewayEndpoint,
  type GatewayReply,
  QordiaError,
  fromBase64,
  toBase64,
  unlessAborted,
} from '@qordia/protocol';

import { giveUp } from './abort';

/** The way of the desk's agents to the models and MCP servers that its manifest lists for them. */
export interface Gateway {
  /**
   * The models and MCP servers that the agent may call: its `endpoints` in the desk's manifest, but
   * for those that the desk keeps it from, each with its URL and the tools there that it may use.
   */
  endpoints(): Promise<GatewayEndpoint[]>;
  /**
   * `fetch` for the URLs of the agent's `endpoints` in the desk's manifest, to give to a model
   * provider's SDK or an MCP client. The desk signs in there itself, with a key or a token that no
   * page or program gets. An SDK that asks for a key takes any text.
   *
   * It is as the browser's, but for two things. What the desk refuses comes back as a response with
   * a `qordia-refused` header: 403, or 429 for a limit, with the reason in its JSON body. SDKs send a
   * request again when `fetch` rejects. And it follows no redirect: with `redirect: 'manual'` the
   * response is the redirect itself, and otherwise it rejects.
   */
  fetch: (input: string | URL | Request, init?: RequestInit) => Promise<Response>;
}

/** The most bytes of a body that one call carries. */
const PART_BYTES = 512 * 1024;

const REDIRECTS = [301, 302, 303, 307, 308];

/** The statuses of responses without a body. */
const EMPTY = [204, 205, 304];

/** The gateway over `connection`, whose requests wait until it has `joined` the desk. */
export function createGateway(connection: Connection, joined: () => Promise<unknown>): Gateway {
  const { invoke } = connection;
  return {
    endpoints: () => invoke('list_endpoints'),
    async fetch(input, init) {
      const request = new Request(input, init);
      const callId = crypto.randomUUID();
      const cancel = giveUp(connection, callId);
      const body = new Uint8Array(await request.arrayBuffer());
      await joined();
      request.signal.throwIfAborted();
      let reply: GatewayReply;
      try {
        reply = await unlessAborted(send(invoke, callId, request, body), request.signal, cancel);
      } catch (error) {
        request.signal.throwIfAborted();
        // The desk may still have a part of the body.
        void cancel();
        return refused(error);
      }
      if (REDIRECTS.includes(reply.status) && request.redirect !== 'manual') {
        void cancel();
        throw new TypeError(`${request.url} redirects elsewhere, where the desk does not follow`);
      }
      const read = () => invoke<string | null>('gateway_read', { callId });
      if (EMPTY.includes(reply.status)) {
        await read();
        return new Response(null, reply);
      }
      return new Response(stream(request, read, cancel), reply);
    },
  };
}

/** Sends `request` with `body`, in parts if it is long. */
async function send(
  invoke: Connection['invoke'],
  callId: string,
  { method, url, headers, signal }: Request,
  body: Uint8Array,
): Promise<GatewayReply> {
  let rest = body;
  while (rest.length > PART_BYTES) {
    await invoke('gateway_write', { callId, body: toBase64(rest.subarray(0, PART_BYTES)) });
    signal.throwIfAborted();
    rest = rest.subarray(PART_BYTES);
  }
  const sent = { callId, method, url, headers: Object.fromEntries(headers), body: toBase64(rest) };
  return invoke('gateway_send', sent);
}

/** The body that `read` gives part by part as somebody reads it, until `request` is aborted. */
function stream(
  request: Request,
  read: () => Promise<string | null>,
  cancel: () => Promise<unknown>,
): ReadableStream<Uint8Array> {
  let abort: () => void;
  return new ReadableStream(
    {
      start: (controller) => {
        abort = () => {
          controller.error(request.signal.reason);
          void cancel();
        };
        request.signal.addEventListener('abort', abort, { once: true });
      },
      pull: async (controller) => {
        const part = await read();
        if (part === null) {
          request.signal.removeEventListener('abort', abort);
          controller.close();
        } else {
          controller.enqueue(fromBase64(part));
        }
      },
      cancel: async () => {
        request.signal.removeEventListener('abort', abort);
        await cancel();
      },
    },
    // Reads nothing ahead, as the desk already does.
    { highWaterMark: 0 },
  );
}

/** What the desk refused with `error`, as a response. Rejects with any other, as `fetch` does. */
function refused(error: unknown): Response {
  const { code, message, details } = QordiaError.from(error);
  const statuses: Partial<Record<ErrorCode, number>> = {
    permission_denied: 403,
    unauthenticated: 403,
    limit_exceeded: 429,
  };
  const status = statuses[code];
  if (status === undefined) {
    throw new TypeError(message, { cause: error });
  }
  const reason = typeof details['reason'] === 'string' ? details['reason'] : code;
  // `x-should-retry` keeps the SDKs of Anthropic and OpenAI from sending it again, but not the AI SDK.
  const headers = { 'qordia-refused': reason, 'x-should-retry': 'false' };
  return Response.json({ error: { type: code, message, reason } }, { status, headers });
}
