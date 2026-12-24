// `@qordia/mcp-server` on the desks of `pnpm test:agents`. npm installs it as it would be published, and
// the MCP Inspector starts it as `qordia add agent` says, in both of MCP's protocol eras. It lists the
// desk's tools and asks nobody anything. Its first use of one asks whether to let it in, in the
// runtime's own window, and what it changes asks again. The records have the trace ids that the
// results carry. A program that is no agent cannot join as one, and no port opens for it. On a
// headless desk it may only read. See docs/mcp.md.
import { deepEqual, equal, match, ok, rejects } from 'node:assert/strict';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { connectAgent } from '@qordia/node';

import { ERAS, inspect } from '../mcp/inspector.mjs';
import { auditRecords } from '../runtime/audit.mjs';
import { bridgeOf } from '../runtime/bridge.mjs';
import { closed, evaluate, openApp, page, until } from '../runtime/devtools.mjs';
import { npmInstall, packNode } from '../runtime/node.mjs';
import { powershell, qordia } from '../runtime/programs.mjs';
import { APPROVAL, answer } from './approvals.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {{ content: { text: string }[], structuredContent: Record<string, unknown>, isError?: boolean, _meta: Record<string, string> }} Result */

/** The processes that run the server now, for PowerShell: its client waits for an answer meanwhile. */
const SERVERS = `Get-CimInstance Win32_Process -Filter "Name='node.exe'" |
  Where-Object CommandLine -Match 'mcp-server.dist.cli' | ForEach-Object ProcessId`;
/** The folder of the MCP client, which has no other part of this repository. */
const CLIENT = resolve('target/agents/client');
const CHANNEL = 'fdc3.channel.1';
const INSTRUMENT = { type: 'fdc3.instrument', id: { ticker: 'AAPL' } };
const TRACE = 'app.qordia/traceId';
/** What the Inspector is told to raise an intent that `chart` handles. */
const RAISE = [
  ...['--method', 'tools/call', '--tool-name', 'raise_intent'],
  ...['--tool-arg', 'intent=ViewChart', '--tool-arg', `context=${JSON.stringify(INSTRUMENT)}`],
];

/**
 * Uses the desk `desk`, whose manifest is `manifest`, as an MCP client does.
 * @param {string} manifest
 * @param {string} desk
 * @param {number} port
 * @param {number} pid
 * @param {Page} blotter
 */
export async function mcp(manifest, desk, port, pid, blotter) {
  const server = serverOf(manifest);
  const bridge = await bridgeOf(desk, pid);
  // The bridge, and the tunnel of the runtime's own requests (ADR 0012).
  const ports = listening(String(pid));
  ok(ports.includes(bridge.url.replace('ws://', '')), ports.join());
  ok(
    ports.every((port) => port.startsWith('127.0.0.1:')),
    ports.join(),
  );
  const instrument = JSON.stringify(INSTRUMENT);
  await evaluate(
    blotter,
    `fdc3.getOrCreateChannel('${CHANNEL}').then((it) => it.broadcast(${instrument}))`,
  );
  /** @type {string[]} */
  const traces = [];
  /** @type {Set<string>} */
  const answered = new Set();
  for (const era of ERAS) {
    const run = (/** @type {string[]} */ ...args) => inspect(server, CLIENT, era, args);
    const { tools } = /** @type {{ tools: { name: string }[] }} */ (
      await run('--strict', '--method', 'tools/list')
    );
    deepEqual(tools.map(({ name }) => name).sort(), ['find_apps', 'get_context', 'raise_intent']);

    const raising = /** @type {Promise<Result>} */ (run(...RAISE));
    await allow(port, 'Claude wants to use your desk', answered);
    await allow(port, 'Claude wants chart to handle ViewChart', answered);
    const chart = await openApp(port, 'app-chart.');
    deepEqual(
      listening(String(pid)),
      ports,
      'the desk listens where it did before the client came',
    );
    ok(Number(powershell(`@(${SERVERS}).Count`)) > 0, 'the server runs');
    deepEqual(listening(SERVERS), [], 'the server listens nowhere');
    await evaluate(chart, "fdc3.addIntentListener('ViewChart', () => undefined).then(() => 1)");
    const raised = await raising;
    ok(!raised.isError, JSON.stringify(raised));
    traces.push(raised._meta[TRACE] ?? '');
    await evaluate(chart, 'void window.close()');
    await closed(port, 'app-chart.', 10_000);

    const reading = /** @type {Promise<{ contents: { text: string }[] }>} */ (
      run('--method', 'resources/read', '--uri', `desk://channels/${CHANNEL}`)
    );
    await allow(port, 'Claude wants to use your desk', answered);
    const { contents } = await reading;
    /** @type {unknown} */
    const text = JSON.parse(contents[0]?.text ?? '');
    const { context, metadata } =
      /** @type {{ context: unknown, metadata: { source: { appId: string } } }} */ (text);
    deepEqual(context, INSTRUMENT);
    equal(metadata.source.appId, 'blotter');
    console.log(`In the ${era} era, an MCP client opened an app and read a channel.`);
  }
  checkRecords(pid, traces);
  await keepsOut(desk, bridge, pid);
}

/**
 * Uses the headless desk `desk`, whose manifest is `manifest`, on the runtime `pid`. Nobody is asked:
 * the server is let in, and may only read.
 * @param {string} manifest
 * @param {string} desk
 * @param {number} pid
 */
export async function headless(manifest, desk, pid) {
  await bridgeOf(desk, pid);
  const server = serverOf(manifest);
  const run = (/** @type {string[]} */ ...args) => inspect(server, CLIENT, 'modern', args);
  const { tools } = /** @type {{ tools: { name: string }[] }} */ (
    await run('--method', 'tools/list')
  );
  deepEqual(
    tools.map(({ name }) => name),
    ['find_apps', 'get_context'],
  );
  const found = /** @type {Result} */ (
    await run('--method', 'tools/call', '--tool-name', 'find_apps')
  );
  deepEqual(
    /** @type {{ appId: string }[]} */ (found.structuredContent['apps']).map(({ appId }) => appId),
    ['chart', 'claude'],
  );
  const refused = /** @type {Result} */ (
    await run(
      ...['--method', 'tools/call', '--tool-name', 'get_context'],
      ...['--tool-arg', 'channelId=acme.private'],
    )
  );
  equal(refused.isError, true);
  match(refused.content[0]?.text ?? '', /^permission_denied/);
  // The Inspector calls only what the desk lists.
  const agent = await connectAgent({ appId: 'claude', desk });
  try {
    const raising = { intent: 'ViewChart', context: INSTRUMENT };
    await rejects(agent.agent.call('raise_intent', raising), { code: 'permission_denied' });
  } finally {
    await agent.close();
  }
  console.log('On a desk without windows, an MCP client read, and changed nothing.');
}

/** Installs the server with npm in the client's folder, from what this repository would publish. */
export function installServer() {
  rmSync(CLIENT, { recursive: true, force: true });
  const { '@qordia/mcp-server': server = '', ...ours } = packNode(
    join(CLIENT, 'packs'),
    '@qordia/mcp-server',
  );
  npmInstall(CLIENT, [server], ours);
}

/**
 * How an MCP client starts the server of the desk whose manifest is `manifest`: with `npx`, as
 * `qordia add agent` says.
 * @param {string} manifest
 */
function serverOf(manifest) {
  const said = qordia('add', 'agent', 'claude', '--client', 'other', '--manifest', manifest);
  /** @type {unknown} */
  const settings = JSON.parse(said.slice(said.indexOf('{')));
  const { mcpServers } =
    /** @type {{ mcpServers: Record<string, import('../mcp/server.mjs').McpServer> }} */ (settings);
  const [server] = Object.values(mcpServers);
  ok(server);
  return server;
}

/**
 * Allows what the desk asks its user for once, which is that `wants`. The next question opens as soon
 * as one is answered, so this passes over the pages `answered`, by their ids, and adds its own.
 * @param {number} port
 * @param {string} wants
 * @param {Set<string>} answered
 */
async function allow(port, wants, answered) {
  const asked = await page(port, APPROVAL, 20_000, answered);
  answered.add(asked.id);
  const title = "document.querySelector('h1')?.textContent";
  await until(asked, `${title} !== undefined`, 10_000);
  equal(await evaluate(asked, title), wants);
  await answer(asked, 'once');
}

/**
 * Checks that each use of a tool has a record with the trace id of its result, among `traces`, and
 * that the user's answers name the program.
 * @param {number} pid
 * @param {string[]} traces
 */
function checkRecords(pid, traces) {
  /** @typedef {{ type: string, app?: { id?: string }, tool?: { name: string, traceId?: string }, program?: { through?: string } }} Used */
  const records = /** @type {Used[]} */ (/** @type {unknown} */ (auditRecords(pid)));
  const its = records.filter(({ app }) => app?.id === 'claude');
  const of = (/** @type {string} */ type) => its.filter((record) => record.type === type);
  const raised = of('agent.called').filter(({ tool }) => tool?.name === 'raise_intent');
  deepEqual(
    raised.map(({ tool }) => tool?.traceId),
    traces,
  );
  const joined = of('agent.connected');
  equal(joined.length, 2 * ERAS.length, 'it is on the desk once its user lets it in');
  for (const { program } of joined) {
    ok(program?.through?.endsWith('node.exe'), JSON.stringify(program));
  }
}

/**
 * Checks that the server cannot join as an app that is no agent, nor with a secret that the desk never
 * made, and that the desk has a record of each.
 * @param {string} desk
 * @param {import('../runtime/bridge.mjs').BridgeFile} bridge
 * @param {number} pid
 */
async function keepsOut(desk, bridge, pid) {
  await rejects(connectAgent({ appId: 'feed', desk, timeout: 5_000 }), {
    code: 'permission_denied',
  });
  // Where a program looks for the desks of this computer's user, with a secret of somebody else's.
  const forged = resolve('target/agents/forged');
  const { LOCALAPPDATA } = process.env;
  mkdirSync(join(forged, 'app.qordia.desktop/bridge'), { recursive: true });
  writeFileSync(
    join(forged, 'app.qordia.desktop/bridge', `${desk}.json`),
    JSON.stringify({ ...bridge, apps: { claude: 'forged' } }),
  );
  process.env['LOCALAPPDATA'] = forged;
  try {
    await rejects(connectAgent({ appId: 'claude', timeout: 5_000 }), { code: 'unauthenticated' });
  } finally {
    process.env['LOCALAPPDATA'] = LOCALAPPDATA;
  }
  const rejected = auditRecords(pid).filter(({ type }) => type === 'bridge.rejected');
  deepEqual(
    rejected.map(({ code }) => code),
    ['permission_denied', 'unauthenticated'],
  );
}

/**
 * The addresses that the processes which the PowerShell `which` gives listen at, in order.
 * @param {string} which
 */
function listening(which) {
  const said = powershell(
    `$ids = @(${which}); Get-NetTCPConnection -State Listen |
      Where-Object { $ids -contains $_.OwningProcess } |
      ForEach-Object { "$($_.LocalAddress):$($_.LocalPort)" }`,
  );
  return said.split(/\r?\n/).filter(Boolean).sort();
}
