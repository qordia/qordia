import type { DesktopAgent } from '@finos/fdc3-standard';
import type { AgentTool, Connection } from '@qordia/protocol';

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

export function createAgent(connection: Connection): ThisAgent {
  // The desk answers some tools through its FDC3 agent, which a page joins only once it has loaded.
  // `window.fdc3` waits for that, so its first answer tells.
  let joined: Promise<unknown> | undefined;
  const join = async (): Promise<unknown> => {
    const { fdc3 } = globalThis as { fdc3?: DesktopAgent };
    return fdc3?.getInfo().catch(() => undefined);
  };
  return {
    tools: () => connection.invoke('list_tools'),
    call: async (name, input = {}, { traceId, signal } = {}) => {
      await (joined ??= join());
      signal?.throwIfAborted();
      const callId = signal && crypto.randomUUID();
      const answer = connection.invoke('call_tool', { name, input, traceId, callId });
      return signal === undefined
        ? answer
        : unlessAborted(answer, signal, () => connection.invoke('cancel_tool', { callId }));
    },
  };
}

/** `answer`, or why `signal` aborted, if that comes first: then it is told to `cancel`. */
function unlessAborted<T>(
  answer: Promise<T>,
  signal: AbortSignal,
  cancel: () => Promise<unknown>,
): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const abort = () => {
      // The desk refuses the call as it is cancelled, or the connection is gone and so is the call.
      cancel().catch(() => undefined);
      reject(signal.reason as Error);
    };
    signal.addEventListener('abort', abort, { once: true });
    answer.then(resolve, reject).finally(() => {
      signal.removeEventListener('abort', abort);
    });
  });
}
