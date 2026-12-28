import type { CallToolResult } from '@modelcontextprotocol/client';
import type { Gateway } from '@qordia/platform';
import { type ErrorCode, QordiaError } from '@qordia/protocol';

/** The results that say why the desk refused a tool: its own words, unlike those of a tool. */
const REFUSALS = new WeakSet<CallToolResult>();

export const isRefusal = (result: CallToolResult): boolean => REFUSALS.has(result);

/** The result of a tool that failed because of `error`: what it was, and not to press the user. */
export function refused(error: unknown): CallToolResult {
  const { code, message, details } = QordiaError.from(error);
  const { reason } = details;
  const why = `${typeof reason === 'string' ? `${code} (${reason})` : code}: ${message}`;
  const denied = code === 'permission_denied';
  const text = why + (denied ? '\nDo not try this again unless the user asks you to.' : '');
  const result: CallToolResult = { content: [{ type: 'text', text }], isError: true };
  // The desk gives each refusal a reason, as this package does. Without one, the text may be a server's.
  if (typeof reason === 'string') REFUSALS.add(result);
  return result;
}

/**
 * `gateway.fetch` for a model provider of the AI SDK, which would send again what the desk refuses for
 * now, such as a call over the agent's limit. This rejects with the desk's refusal instead, a
 * `QordiaError`, and the SDK gives up at once.
 */
export function deskFetch(gateway: Pick<Gateway, 'fetch'>): Gateway['fetch'] {
  return async (input, init) => {
    const response = await gateway.fetch(input, init);
    if (!response.headers.has('qordia-refused')) return response;
    const { error } = (await response.json()) as {
      error: { type: ErrorCode; message: string; reason: string };
    };
    const { type: code, message, reason } = error;
    throw new QordiaError({ code, message, details: { reason } });
  };
}
