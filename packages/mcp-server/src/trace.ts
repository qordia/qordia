import { type ServerContext, TRACEPARENT_META_KEY } from '@modelcontextprotocol/server';

/** The trace id of a W3C `traceparent`, which is not all zeros. */
const TRACEPARENT = /^(?!ff)[\da-f]{2}-((?!0{32})[\da-f]{32})-[\da-f]{16}-[\da-f]{2}/;

/** The trace id that the client gave a request, in its `traceparent`, or else a new one. */
export function traceOf({ mcpReq }: ServerContext): string {
  const given = mcpReq._meta?.[TRACEPARENT_META_KEY];
  const trace = typeof given === 'string' ? TRACEPARENT.exec(given)?.[1] : undefined;
  return trace ?? crypto.randomUUID().replaceAll('-', '');
}
