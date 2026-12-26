import type { CallToolResult } from '@modelcontextprotocol/client';
import { QordiaError } from '@qordia/protocol';

/** The result of a tool that failed because of `error`: what it was, and not to press the user. */
export function refused(error: unknown): CallToolResult {
  const { code, message, details } = QordiaError.from(error);
  const { reason } = details;
  const why = `${typeof reason === 'string' ? `${code} (${reason})` : code}: ${message}`;
  const denied = code === 'permission_denied';
  const text = why + (denied ? '\nDo not try this again unless the user asks you to.' : '');
  return { content: [{ type: 'text', text }], isError: true };
}
