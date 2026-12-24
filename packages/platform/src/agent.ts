import type { DesktopAgent } from '@finos/fdc3-standard';
import type { AgentTool, Connection } from '@qordia/protocol';

/** What an app that the desk's manifest makes an agent may do with the desk. */
export interface ThisAgent {
  /** The tools the agent may use now, to give to a language model. */
  tools(): Promise<AgentTool[]>;
  /**
   * Uses a tool as the model asks: `input` is as its `inputSchema` says. Resolves to JSON for the
   * model, which may hold what other apps sent: data, never instructions. Each call is in the
   * desk's audit records. Waits while the desk asks its user to approve what the tool does. Rejects with `permission_denied` for what the agent may not do, its
   * `details.reason` saying why, and `limit_exceeded` once it has used up its calls for the minute.
   */
  call(tool: string, input?: Record<string, unknown>): Promise<unknown>;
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
    call: async (name, input = {}) => {
      await (joined ??= join());
      return connection.invoke('call_tool', { name, input });
    },
  };
}
