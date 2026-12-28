/** What a chat runs on: the desk's model, its tools, and those of its MCP servers. */
import { type McpOptions, deskTools, labelled, mcpClient } from '@qordia/agent';
import { aiTools, deskFetch } from '@qordia/agent/ai-sdk';
import type { GatewayEndpoint } from '@qordia/platform';
import { failures } from '@qordia/ui-kit';

import type { NewSetting } from './chat';
import type { Desk } from './desk';
import { instructions } from './instructions';
import { type ModelEndpoint, modelAt } from './model';
import { whileSeen } from './readings';

const failed = failures('the copilot');

/** A tool as its server describes it. */
export type DescribedTool = Parameters<McpOptions['approve']>[0];

/** What a chat's setting asks of the window. */
export interface Asks {
  /** Whether the copilot may see what the desk's apps share. */
  seen: () => boolean;
  /** Asks the user about a tool of `server` that it now describes in other words. */
  approve: (server: string, tool: DescribedTool) => Promise<boolean>;
  /** Tells the user that a chat goes without the tools of `server`. */
  away: (server: string) => void;
}

/** Answers what makes the setting of each new chat of the copilot, called `title`. */
export function settings(
  { agent, gateway, state }: Pick<Desk, 'agent' | 'gateway' | 'state'>,
  title: string,
  endpoint: ModelEndpoint,
  endpoints: GatewayEndpoint[],
  { seen, approve, away }: Asks,
): NewSetting {
  // What says that the user turned the context off is the copilot's own, and no data of the desk's.
  const desk = whileSeen(labelled(deskTools(agent), 'the desk'), seen);
  const servers = endpoints
    .filter(({ kind, tools }) => kind === 'mcp' && tools.length > 0)
    .map(({ id }) => {
      const asks = (tool: DescribedTool) => approve(id, tool);
      return { id, tools: mcpClient(id, { gateway, state, approve: asks }) };
    });
  return async (signal) => {
    const outside = servers.map(({ id, tools }) => ({
      ...labelled(tools, `the server ${id}`),
      listTools: () =>
        tools.listTools().catch((error: unknown) => {
          signal.throwIfAborted();
          failed(`list the tools of ${id}`)(error);
          away(id);
          return { tools: [] };
        }),
    }));
    return {
      model: await modelAt(endpoint, deskFetch(gateway)),
      tools: await aiTools(desk, ...outside),
      desk,
      instructions: instructions(title),
    };
  };
}
