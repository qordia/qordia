// `pnpm test:mcp`: AI0's acceptance for `qordia mcp`, with the MCP Inspector from the command line.
// `qordia create` makes a desk whose manifest is then broken, and the desk's `.mcp.json` starts the
// server as an AI coding tool would, on the CLI built in this repository. In both of the Inspector's
// protocol eras, 2025's `initialize` and MCP 2026-07-28, the server lists its tools with no problem
// that `--strict` finds, `validate` gives the problems `qordia validate` prints, and `read_doc`
// reads the page a problem names. Started as the desk's `.cursor/mcp.json` says, in another folder,
// as Cursor may, it checks the same desk. See docs/ai-coding-tools.md.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

import { serverOf } from './server.mjs';

const ROOT = resolve(import.meta.dirname, '../..');
const CLI = join(ROOT, 'packages/cli');
const INSPECTOR = join(ROOT, 'node_modules/@modelcontextprotocol/inspector');
const TOOLS = ['add', 'read_doc', 'schema', 'search_docs', 'validate'];

const work = mkdtempSync(join(tmpdir(), 'qordia-mcp-'));
try {
  const desk = brokenDesk();
  const printed = qordiaValidate(desk);
  const server = serverOf(desk);
  const validate = ['--method', 'tools/call', '--tool-name', 'validate'];
  for (const era of ['legacy', 'modern']) {
    const { tools } = /** @type {{ tools: { name: string }[] }} */ (
      inspect(server, desk, era, ['--strict', '--method', 'tools/list'])
    );
    deepEqual(tools.map(({ name }) => name).sort(), TOOLS);
    const checked = /** @type {Checked} */ (inspect(server, desk, era, validate));
    equal(checked.content[0]?.text, printed);
    equal(checked.structuredContent.ok, false);
    const docs = /see (https:\/\/qordia\.app\/\S+)/.exec(printed)?.[1] ?? '';
    const page = /** @type {{ content: { text: string }[] }} */ (
      inspect(server, desk, era, [
        '--method',
        'tools/call',
        '--tool-name',
        'read_doc',
        '--tool-arg',
        `url=${docs}`,
      ])
    );
    ok(page.content[0]?.text.startsWith('# The desk manifest'), `read_doc ${docs}`);
    console.log(
      `In the ${era} era, qordia mcp listed its tools and checked the desk as qordia validate.`,
    );
  }
  const cursor = serverOf(desk, '.cursor/mcp.json');
  const elsewhere = /** @type {Checked} */ (inspect(cursor, work, 'modern', validate));
  equal(elsewhere.content[0]?.text, printed);
  console.log("Started as Cursor's file says, in another folder, qordia mcp checked the desk.");
} finally {
  rmSync(work, { recursive: true, force: true });
}

/**
 * A new desk whose second app is on plain HTTP, which the runtime refuses, with this repository's
 * CLI where `npm install` would put it.
 */
function brokenDesk() {
  const desk = join(work, 'broken-desk');
  execFileSync(process.execPath, [
    join(CLI, 'dist/cli.js'),
    'create',
    desk,
    '--template',
    'vanilla',
    '--no-install',
  ]);
  const manifest = join(desk, 'qordia.json');
  const text = readFileSync(manifest, 'utf8');
  const broken = text.replace('"apps/details/dist/index.html"', '"http://details.example/"');
  ok(broken !== text, 'the desk has no app details');
  writeFileSync(manifest, broken);
  mkdirSync(join(desk, 'node_modules/@qordia'), { recursive: true });
  symlinkSync(CLI, join(desk, 'node_modules/@qordia/cli'), 'junction');
  return desk;
}

/**
 * What `qordia validate` prints in `desk`, where it fails.
 * @param {string} desk
 */
function qordiaValidate(desk) {
  const run = spawnSync(process.execPath, [join(CLI, 'dist/cli.js'), 'validate'], {
    cwd: desk,
    encoding: 'utf8',
  });
  equal(run.status, 1, 'qordia validate found no problem');
  return run.stdout.trimEnd();
}

/** @typedef {{ content: { text: string }[], structuredContent: { ok: boolean } }} Checked */

/**
 * Runs the Inspector in `era` with `args` against `server`, started in `cwd`, and gives its result.
 * @param {import('./server.mjs').McpServer} server
 * @param {string} cwd
 * @param {string} era
 * @param {string[]} args
 * @returns {unknown}
 */
function inspect({ command, args: serverArgs }, cwd, era, args) {
  const launcher = join(INSPECTOR, 'clients/launcher/build/index.js');
  const cli = ['--cli', '--protocol-era', era, '--format', 'json', '--cwd', cwd, ...args];
  const run = spawnSync(process.execPath, [launcher, ...cli, '--', command, ...serverArgs], {
    encoding: 'utf8',
  });
  if (run.status !== 0) {
    /** @type {unknown} */
    const parsed = JSON.parse(readFileSync(join(INSPECTOR, 'package.json'), 'utf8'));
    const { engines } = /** @type {{ engines: { node: string } }} */ (parsed);
    throw new Error(
      `the Inspector failed in the ${era} era (${run.stderr.trim()}). It needs Node.js ` +
        `${engines.node}, and this is ${process.version}.`,
    );
  }
  /** @type {unknown} */
  const parsed = JSON.parse(run.stdout);
  return /** @type {{ result: unknown }} */ (parsed).result;
}
