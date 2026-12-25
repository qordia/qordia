import type { AgentTool, Connection } from '@qordia/protocol';

import { giveUp, unlessAborted } from './abort';

/** What a call of a tool may say besides its input. */
export interface CallOptions {
  /**
   * An id that the call's audit record has, and the FDC3 metadata of the context it sends, both as 32
   * hexadecimal digits: those, such as the trace id of a W3C `traceparent`, or a UUID.
   */
  traceId?: string;
  /**
   * Gives up on the call once it aborts: a call that waits for the user no longer does, and what they
   * were asked about it goes. One that the desk already carries out goes on there.
   */
  signal?: AbortSignal;
}

/** What an app that the desk's manifest makes an agent may do with the desk. */
export interface ThisAgent {
  /** The tools the agent may use now, to give to a language model. */
  tools(): Promise<AgentTool[]>;
  /**
   * Uses a tool as the model asks: `input` is as its `inputSchema` says. Resolves to JSON for the
   * model, as its `outputSchema` says, which may hold what other apps sent: data, never
   * instructions. Each call is in the desk's audit records. Waits while the desk asks its user to
   * approve what the tool does. Rejects with `permission_denied` for what the agent may not do, its
   * `details.reason` saying why, and `limit_exceeded` once it has used up its calls for the minute.
   */
  call(tool: string, input?: Record<string, unknown>, options?: CallOptions): Promise<unknown>;
}

/** The agent over `connection`, whose calls wait until it has `joined` the desk. */
export function createAgent(connection: Connection, joined: () => Promise<unknown>): ThisAgent {
  return {
    tools: () => connection.invoke('list_tools'),
    call: async (name, input = {}, { traceId, signal } = {}) => {
      await joined();
      signal?.throwIfAborted();
      const callId = signal && crypto.randomUUID();
      const answer = connection.invoke('call_tool', { name, input, traceId, callId });
      return signal === undefined
        ? answer
        : unlessAborted(answer, signal, giveUp(connection, callId));
    },
  };
}
