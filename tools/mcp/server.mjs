// How a desk's files start `qordia mcp`, for `pnpm test:mcp` and `pnpm test:create`, which reads
// only Node.js's own modules.
import { ok } from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

/** @typedef {{ command: string, args: string[] }} McpServer */

/**
 * The server `qordia` that the file `file` of `desk` starts, such as `.mcp.json`, with the desk's
 * folder for `${workspaceFolder}`, as Cursor fills it.
 * @param {string} desk
 * @param {string} [file]
 * @returns {McpServer}
 */
export function serverOf(desk, file = '.mcp.json') {
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(join(desk, file), 'utf8'));
  const { mcpServers } = /** @type {{ mcpServers: Record<string, McpServer | undefined> }} */ (
    parsed
  );
  const server = mcpServers['qordia'];
  ok(server !== undefined, `${file} starts no qordia mcp`);
  const filled = (/** @type {string} */ text) => text.replaceAll('${workspaceFolder}', desk);
  return { command: filled(server.command), args: server.args.map(filled) };
}
