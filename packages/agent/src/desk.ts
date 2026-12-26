import type { CallToolResult, Tool } from '@modelcontextprotocol/client';
import type { AgentTool, CallOptions, ThisAgent } from '@qordia/platform';

import { refused } from './refused';
import type { ToolSource, ToolUse } from './source';

/** The desk's tools: those that `agent` may use, of `@qordia/platform` or of `@qordia/node`'s desk. */
export function deskTools(agent: ThisAgent): ToolSource & {
  callTool(use: ToolUse, options?: CallOptions): Promise<CallToolResult>;
} {
  return {
    listTools: async () => ({ tools: (await agent.tools()).map(described) }),
    callTool: async ({ name, arguments: input = {} }, options) => {
      try {
        return answered(await agent.call(name, input, options));
      } catch (error) {
        options?.signal?.throwIfAborted();
        return refused(error);
      }
    },
  };
}

/** `tool` as MCP describes one. The desk approves changes whatever a client makes of the hints. */
function described({ name, description, risk, inputSchema, outputSchema }: AgentTool): Tool {
  return {
    name,
    description,
    inputSchema: inputSchema as Tool['inputSchema'],
    ...(outputSchema && { outputSchema }),
    annotations: { readOnlyHint: risk === 'read', destructiveHint: risk === 'irreversible' },
  };
}

/** The result of a tool that answered `answer`: an object, or null from one that only does something. */
function answered(answer: unknown): CallToolResult {
  const content = [{ type: 'text' as const, text: JSON.stringify(answer ?? { done: true }) }];
  const structured = answer as Record<string, unknown> | null;
  return { content, ...(structured !== null && { structuredContent: structured }) };
}
