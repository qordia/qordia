#!/usr/bin/env node
/**
 * `qordia-mcp-server --app <id> --desk <id>`: the desk, served to the MCP client that started this
 * program, over standard input and output.
 */
import { parseArgs } from 'node:util';

import { StdioServerTransport } from '@modelcontextprotocol/server/stdio';
import { connectAgent } from '@qordia/node';

import { serveDesk } from './server';

const USAGE =
  'usage: qordia-mcp-server --app <id> [--desk <id>]\n\n' +
  "  --app   the id of the app in the desk's manifest that this program is, with an `agent` section\n" +
  '  --desk  the id of the desk, if more than one has the app\n\n' +
  'An MCP client starts it: see https://qordia.app/docs/mcp.';

try {
  const { values } = parseArgs({
    options: { app: { type: 'string' }, desk: { type: 'string' } },
  });
  const { app: appId, desk } = values;
  if (appId === undefined) {
    throw new Error('--app is missing');
  }
  // Standard output is the connection to the client.
  console.log = console.info = console.debug = console.error;
  serveDesk({
    connect: () => connectAgent({ appId, ...(desk !== undefined && { desk }), timeout: 0 }),
    wire: new StdioServerTransport(),
  });
  // What still waits for the desk does not keep the program once its client left.
  process.stdin.once('end', () => setTimeout(() => process.exit(), 1_000).unref());
} catch (error) {
  console.error(`${error instanceof Error ? error.message : String(error)}\n\n${USAGE}`);
  process.exitCode = 1;
}
