// The MCP Inspector from the command line, for `pnpm test:mcp` and `pnpm test:agents`.
import { execFile } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';

const INSPECTOR = resolve(
  import.meta.dirname,
  '../../node_modules/@modelcontextprotocol/inspector',
);

/** The Inspector's protocol eras: 2025's `initialize`, and MCP 2026-07-28. */
export const ERAS = ['legacy', 'modern'];

/**
 * What the Inspector exits with when a tool answers with an error, which it prints as any result, and
 * when the server does, which it prints elsewhere.
 */
const TOOL_FAILED = 5;

/**
 * Runs the Inspector in `era` with `args` against `server`, started in `cwd`, and gives its result.
 * @param {import('./server.mjs').McpServer} server
 * @param {string} cwd
 * @param {string} era
 * @param {string[]} args
 * @returns {Promise<unknown>}
 */
export async function inspect({ command, args: serverArgs }, cwd, era, args) {
  const launcher = join(INSPECTOR, 'clients/launcher/build/index.js');
  const cli = ['--cli', '--protocol-era', era, '--format', 'json', '--cwd', cwd, ...args];
  const all = [launcher, ...cli, '--', command, ...serverArgs];
  const run = promisify(execFile)(process.execPath, all).catch((/** @type {unknown} */ error) => {
    const failed = /** @type {Error & { code: number, stdout: string }} */ (error);
    if (failed.code === TOOL_FAILED && failed.stdout !== '') return failed;
    /** @type {unknown} */
    const parsed = JSON.parse(readFileSync(join(INSPECTOR, 'package.json'), 'utf8'));
    const { engines } = /** @type {{ engines: { node: string } }} */ (parsed);
    throw new Error(
      `the Inspector failed in the ${era} era (${failed.message}). It needs Node.js ` +
        `${engines.node}, and this is ${process.version}.`,
      { cause: error },
    );
  });
  /** @type {unknown} */
  const answered = JSON.parse((await run).stdout);
  return /** @type {{ result: unknown }} */ (answered).result;
}
