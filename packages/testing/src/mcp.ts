/**
 * The desk as an MCP client sees it, such as Claude Desktop, for tests on Node.js.
 *
 * @packageDocumentation
 */
import type { Client } from '@modelcontextprotocol/client';

import type { TestApp } from './options';
import { clientOf, placeOf } from './place';

/**
 * An MCP client of the server that `@qordia/mcp-server` is for `agent`, without a program or a bridge
 * between them. Closing it leaves the test desk as it is.
 */
export function mcpClientOf(agent: TestApp): Promise<Client> {
  return clientOf(() => Promise.resolve(placeOf(agent)));
}
