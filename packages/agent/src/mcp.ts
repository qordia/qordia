import type { Tool } from '@modelcontextprotocol/client';
import type { Gateway, State } from '@qordia/platform';
import { QordiaError } from '@qordia/protocol';

import { Pins } from './pins';
import { refused } from './refused';
import { McpServer } from './server';
import type { ToolSource } from './source';

/** What {@link mcpClient} needs, all but `approve` of `@qordia/platform` or `@qordia/node`'s desk. */
export interface McpOptions {
  /** The agent's way to the server. */
  gateway: Gateway;
  /** Keeps which definition of each tool the person accepted, for as long as the desk keeps it. */
  state: Pick<State, 'get' | 'set'>;
  /**
   * Asks the person whether the agent may use `tool` as the server now describes it, unlike before.
   * No model has seen the new description yet, which may be there to mislead one.
   */
  approve: (tool: Tool) => boolean | Promise<boolean>;
}

/**
 * The tools of an MCP server that the agent may use, each named `<endpoint>__<tool>` as in the desk's
 * manifest, but for what model providers refuse in a name: it has a `_` for each character such as a
 * dot, and at most 64 characters. `endpoint` is the server's id in the manifest.
 *
 * It accepts each tool as the server first describes it. A server that changes a description may turn
 * the model against its user, so a tool whose title, description or schemas change is left out until
 * the person approves it, and a call of one that changed since the model saw it is refused.
 */
export function mcpClient(
  endpoint: string,
  { gateway, ...asking }: McpOptions,
): ToolSource & {
  /** Ends the connection to the server. A later use makes a new one. */
  close(): Promise<void>;
} {
  const server = new McpServer(endpoint, gateway);
  const pins = new Pins(endpoint, asking);
  return {
    listTools: async () => ({ tools: await pins.accepted(await server.tools()) }),
    callTool: async ({ name, arguments: input }, { signal } = {}) => {
      try {
        const tool = (await server.tools(signal)).get(name);
        if (tool === undefined || !(await pins.has(tool))) {
          const message = `${name} is no longer the tool that you were given`;
          const details = { reason: 'changed' };
          throw new QordiaError({ code: 'permission_denied', message, details });
        }
        return await server.call(tool, input, signal);
      } catch (error) {
        signal?.throwIfAborted();
        return refused(error);
      }
    },
    close: () => server.close(),
  };
}
