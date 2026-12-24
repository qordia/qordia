import {
  type CallToolResult,
  type ServerContext,
  TRACEPARENT_META_KEY,
} from '@modelcontextprotocol/server';
import { QordiaError } from '@qordia/protocol';

/** Where a result says which trace id the call's audit record has. */
const TRACE = 'app.qordia/traceId';

/** The trace id of a W3C `traceparent`, which is not all zeros. */
const TRACEPARENT = /^(?!ff)[\da-f]{2}-((?!0{32})[\da-f]{32})-[\da-f]{16}-[\da-f]{2}/;

/** The trace id that the client gave a request, in its `traceparent`, or else a new one. */
export function traceOf({ mcpReq }: ServerContext): string {
  const given = mcpReq._meta?.[TRACEPARENT_META_KEY];
  const trace = typeof given === 'string' ? TRACEPARENT.exec(given)?.[1] : undefined;
  return trace ?? crypto.randomUUID().replaceAll('-', '');
}

/** The `_meta` of a result whose call has the trace id `trace`. */
export function traced(trace: string): Record<string, unknown> {
  return { [TRACE]: trace };
}

/** The result of a tool that answered `answer`: an object, or null from one that only does something. */
export function answered(answer: unknown, trace: string): CallToolResult {
  const content = [{ type: 'text' as const, text: JSON.stringify(answer ?? { done: true }) }];
  const structured = answer as Record<string, unknown> | null;
  return {
    content,
    ...(structured !== null && { structuredContent: structured }),
    _meta: traced(trace),
  };
}

/** The result of a tool that failed because of `error`. */
export function refused(error: unknown, trace: string): CallToolResult {
  return {
    content: [{ type: 'text', text: refusal(error) }],
    isError: true,
    _meta: traced(trace),
  };
}

/** What a model is told of a use of a tool that failed: {@link why}, and not to press the user. */
export function refusal(error: unknown): string {
  const denied = QordiaError.from(error).code === 'permission_denied';
  return why(error) + (denied ? '\nDo not try this again unless the user asks you to.' : '');
}

/** The code, the reason if it has one, and the message of `error`. */
export function why(error: unknown): string {
  const { code, message, details } = QordiaError.from(error);
  const reason = details['reason'];
  return `${typeof reason === 'string' ? `${code} (${reason})` : code}: ${message}`;
}
