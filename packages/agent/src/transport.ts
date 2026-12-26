/** The MCP SDK's transport over the desk's gateway. */
import { StreamableHTTPClientTransport } from '@modelcontextprotocol/client';
import type { Gateway } from '@qordia/platform';
import { type ErrorCode, QordiaError } from '@qordia/protocol';

type Send = StreamableHTTPClientTransport['send'];

/**
 * Sends over `gateway`, and ends a request that the agent gives up on. For servers of the revisions
 * before 2026, the SDK's own only tells the server, while the desk may still ask its user about it.
 */
export class DeskTransport extends StreamableHTTPClientTransport {
  /** What ends each request that has no response yet, by its id. */
  readonly #waiting = new Map<unknown, AbortController>();

  constructor(url: URL, gateway: Gateway) {
    super(url, { fetch: asking(gateway) });
  }

  override async send(...[message, options]: Parameters<Send>): Promise<void> {
    if (Array.isArray(message) || !('method' in message)) {
      return super.send(message, options);
    }
    if (message.method === 'notifications/cancelled') {
      this.#waiting.get(message.params?.['requestId'])?.abort();
    }
    if (!('id' in message) || options?.requestSignal !== undefined) {
      return super.send(message, options);
    }
    const stop = new AbortController();
    this.#waiting.set(message.id, stop);
    try {
      await super.send(message, { ...options, requestSignal: stop.signal });
    } finally {
      this.#waiting.delete(message.id);
    }
  }
}

/** `fetch` of `gateway`, which rejects with what the desk refuses: no answer of the server's. */
function asking(gateway: Gateway) {
  return async (url: string | URL, init?: RequestInit): Promise<Response> => {
    // The stream of what a server says unasked would hold one of the few that the agent may have.
    if (init?.method === 'GET' && !new Headers(init.headers).has('last-event-id')) {
      return new Response(null, { status: 405 });
    }
    const response = await gateway.fetch(url, init);
    if (response.headers.has('qordia-refused')) {
      const { error } = (await response.json()) as {
        error: { type: ErrorCode; message: string; reason: string };
      };
      const { type: code, message, reason } = error;
      throw new QordiaError({ code, message, details: { reason } });
    }
    return response;
  };
}
