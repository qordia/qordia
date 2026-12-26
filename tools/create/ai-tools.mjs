// What `tools/create/run.mjs` checks of a new desk for AI coding tools: the files they read, and
// that the server its `.mcp.json` names answers as a tool starts it. Its programs run
// asynchronously, as that script's must.
import { match, ok } from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { createInterface } from 'node:readline';

import { serverOf } from '../mcp/server.mjs';

const SKILLS = join(import.meta.dirname, '../../templates/skills');

/**
 * Checks that `desk` holds what AI coding tools read, and that the server its `.mcp.json` names
 * answers MCP's 2025 handshake, lists its tools and reads a page of the docs it ships.
 * @param {string} desk
 * @param {NodeJS.ProcessEnv} env
 */
export async function forAiTools(desk, env) {
  const skills = ['.agents', '.claude'].flatMap((tools) =>
    readdirSync(SKILLS).map((skill) => `${tools}/skills/${skill}/SKILL.md`),
  );
  for (const file of ['AGENTS.md', 'CLAUDE.md', '.cursor/mcp.json', ...skills]) {
    ok(existsSync(join(desk, file)), `the desk has no ${file}`);
  }
  const { command, args } = serverOf(desk);
  const server = spawn(command, args, { cwd: desk, env, stdio: ['pipe', 'pipe', 'inherit'] });
  // Also when it could not start, or the timer ended it.
  const closed = new Promise((done) => server.once('close', done));
  const replies = createInterface({ input: server.stdout })[Symbol.asyncIterator]();
  const stalled = setTimeout(() => server.kill(), 60_000);
  /**
   * Sends the request `method` with `params`, and gives the result of the answer.
   * @param {number} id
   * @param {string} method
   * @param {object} params
   * @returns {Promise<unknown>}
   */
  const ask = async (id, method, params) => {
    server.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id, method, params })}\n`);
    /** @type {IteratorResult<string, unknown>} */
    const next = await replies.next();
    ok(next.done !== true, `qordia mcp ended before it answered ${method}`);
    /** @type {unknown} */
    const parsed = JSON.parse(next.value);
    const reply = /** @type {{ id?: number, result?: unknown }} */ (parsed);
    ok(reply.id === id && reply.result !== undefined, `${method}: ${next.value}`);
    return reply.result;
  };
  try {
    const client = { name: 'test', version: '1.0.0' };
    const opened = /** @type {{ serverInfo: { name: string } }} */ (
      await ask(1, 'initialize', {
        protocolVersion: '2025-06-18',
        capabilities: {},
        clientInfo: client,
      })
    );
    ok(opened.serverInfo.name === 'qordia');
    server.stdin.write(
      `${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`,
    );
    const { tools } = /** @type {{ tools: unknown[] }} */ (await ask(2, 'tools/list', {}));
    ok(tools.length === 5, `qordia mcp has ${String(tools.length)} tools`);
    const read = { name: 'read_doc', arguments: { url: '/docs/start' } };
    const { content } = /** @type {{ content: { text: string }[] }} */ (
      await ask(3, 'tools/call', read)
    );
    match(content[0]?.text ?? '', /^# Build and run a desk/);
  } finally {
    // It ends when its input does, or the timer ends it.
    server.stdin.end();
    await closed;
    clearTimeout(stalled);
  }
  console.log('   The desk has what AI coding tools read, and qordia mcp answered.');
}
