// `pnpm test:agents`: runs a desk on the real runtime, whose user signs in, with an agent in a
// window and one outside the desk, which joins with `@qordia/node`. Each reads a channel through
// FDC3 and through its tool, and is refused what changes something, whichever way it asks. The user
// lets the one outside in first, in a window that names its program, and so does its record. The
// audit file, which `qordia audit verify` checks, names the agent and the user for each use of a
// tool. A third agent changes things, as the user allows and denies it. Then machine policy keeps
// the agents off the desk. An MCP client uses the desk through `@qordia/mcp-server` as well, and on a
// desk of their own agents ask models and an MCP server (`gateway.mjs`). Then Qordia's copilot works on
// the example desk (`copilot.mjs`). Windows only for now. See docs/agents.md, docs/mcp.md,
// docs/gateway.md and docs/copilot.md.
import { deepEqual, equal, ok, rejects } from 'node:assert/strict';

import { connect } from '@qordia/node';

import { auditRecords } from '../runtime/audit.mjs';
import { call, evaluate, invoke, openApp, page, pages, until } from '../runtime/devtools.mjs';
import { build, drive, forget, testApp, testPolicy, writeDesk } from '../runtime/launch.mjs';
import { SIGN_IN_PAGE, clickSignIn, serveSignIn } from '../sign-in/serve.mjs';
import { signIn } from '../sign-in/user.mjs';
import { APPROVAL, answer, approvals } from './approvals.mjs';
import { copilot } from './copilot.mjs';
import { gateway } from './gateway.mjs';
import { headless, installServer, mcp } from './mcp.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('../runtime/audit.mjs').AuditRecord} AuditRecord */

const ID = 'agents-test';
const DIR = 'target/agents';
const CHANNEL = 'fdc3.channel.1';
const INSTRUMENT = { type: 'fdc3.instrument', id: { ticker: 'AAPL' } };
/** The tools of what each agent tries to change, through FDC3 and by their names. */
const CHANGES = ['share_context', 'raise_intent'];

build();
const signing = await serveSignIn((url) => signIn(url, 'dana'));
const desk = writeDesk(DIR, manifest(signing.issuer));
try {
  await run('allowed', {}, readAndRefuse);
  await run('approved', {}, approvals);
  installServer();
  await run('mcp', {}, (port, pid, blotter) => mcp(desk, ID, port, pid, blotter));
  await runHeadless();
  await gateway();
  await copilot();
  await run('refused', { AgentsEnabled: false }, keepOff);
  console.log('Agents: all checks passed.');
} finally {
  signing.close();
  forget(ID);
}

/**
 * Runs `test` on the desk under the machine policy `policy`, once its user has signed in and the
 * window of `blotter` is open.
 * @param {string} name
 * @param {object} policy
 * @param {(port: number, pid: number, blotter: Page) => Promise<void>} test
 */
async function run(name, policy, test) {
  forget(ID);
  const env = { ...signing.env, ...testPolicy(DIR, name, policy) };
  const signedIn = async (/** @type {number} */ port, /** @type {number} */ pid) => {
    await clickSignIn(await page(port, SIGN_IN_PAGE, 60_000));
    await test(port, pid, await openApp(port, 'app-blotter.'));
  };
  await drive(desk, `${DIR}/${name}.log`, signedIn, env);
}

/** Runs a desk without windows, which nobody signs in to, with an app and an MCP client's agent. */
async function runHeadless() {
  const id = `${ID}-headless`;
  const apps = manifest('').apps.filter(({ appId }) => ['chart', 'claude'].includes(appId));
  const plain = { platform: { id, name: 'Headless agents test' }, apps, modules: [] };
  const without = writeDesk(`${DIR}/headless`, plain);
  const test = (/** @type {number} */ _, /** @type {number} */ pid) => headless(without, id, pid);
  forget(id);
  try {
    await drive(without, `${DIR}/headless.log`, test, {}, ['--headless']);
  } finally {
    forget(id);
  }
}

/**
 * Has both agents read and try to change something, and checks what they got and the records of it.
 * @param {number} port
 * @param {number} pid
 * @param {Page} blotter
 */
async function readAndRefuse(port, pid, blotter) {
  const assistant = await openApp(port, 'app-assistant.');
  const instrument = JSON.stringify(INSTRUMENT);
  const channel = `fdc3.getOrCreateChannel('${CHANNEL}')`;
  await evaluate(blotter, `${channel}.then((it) => it.broadcast(${instrument}))`);
  checkRead(
    await evaluate(assistant, `${channel}.then((it) => it.getCurrentContextWithMetadata())`),
  );
  const input = { channelId: CHANNEL };
  checkRead(await call(assistant, 'call_tool', { name: 'get_context', input }));

  const refused = (/** @type {string} */ change, /** @type {string} */ why) =>
    evaluate(assistant, `${change}.then(() => 'done', (error) => ${why})`);
  const broadcast = `${channel}.then((it) => it.broadcast(${instrument}))`;
  equal(await refused(broadcast, 'error.message'), 'AccessDenied');
  const raise = `fdc3.raiseIntent('ViewOrders', ${instrument})`;
  equal(await refused(raise, 'error.message'), 'ResolverUnavailable');
  for (const tool of CHANGES) {
    const code = await refused(invoke('call_tool', { name: tool }), 'error.code');
    equal(code, 'permission_denied', tool);
  }
  await outside(port);
  checkRecords(pid);
}

/**
 * What the agent outside the desk does, once it is let in: the same as the one in a window.
 * @param {number} port
 */
async function outside(port) {
  const joined = connect({ appId: 'prices', desk: ID, timeout: 60_000 });
  const asked = await page(port, APPROVAL, 60_000);
  const text = 'document.body.innerText';
  await until(asked, `${text}.includes('Prices wants to use your desk')`, 20_000);
  const shown = /** @type {string} */ (await evaluate(asked, text));
  ok(shown.includes(process.execPath), `it names the program that connected: ${shown}`);
  await answer(asked, 'once');
  const program = await joined;
  try {
    const { agent, fdc3 } = program;
    deepEqual(
      (await agent.tools()).map(({ name }) => name),
      ['find_apps', 'get_context'],
    );
    const channel = await fdc3.getOrCreateChannel(CHANNEL);
    checkRead(await channel.getCurrentContextWithMetadata());
    checkRead(await agent.call('get_context', { channelId: CHANNEL }));
    await rejects(channel.broadcast(INSTRUMENT), { message: 'AccessDenied' });
    await rejects(fdc3.raiseIntent('ViewOrders', INSTRUMENT), { message: 'ResolverUnavailable' });
    for (const tool of CHANGES) {
      await rejects(agent.call(tool), { code: 'permission_denied' });
    }
  } finally {
    await program.close();
  }
}

/**
 * Checks that a tool gave the blotter's context with its metadata.
 * @param {unknown} answer
 */
function checkRead(answer) {
  const { context, metadata } =
    /** @type {{ context: unknown, metadata: { source: { appId: string }, traceId: string } }} */ (
      answer
    );
  deepEqual(context, INSTRUMENT);
  equal(metadata.source.appId, 'blotter');
  ok(metadata.traceId);
}

/**
 * Checks the records of what both agents did on the runtime `pid`.
 * @param {number} pid
 */
function checkRecords(pid) {
  const records = auditRecords(pid);
  for (const id of ['assistant', 'prices']) {
    const its = records.filter((record) => appOf(record) === id);
    const connected = its.filter(({ type }) => type === 'agent.connected');
    equal(connected.length, 1, `${id} joined once`);
    const through = /** @type {{ through?: string } | undefined} */ (connected[0]?.['program']);
    equal(through?.through, id === 'prices' ? process.execPath : undefined);
    const used = its.filter(({ type }) => type === 'agent.called');
    ok(
      used.every(({ user }) => user !== undefined),
      'each names the user',
    );
    const read = used.filter((record) => record.code === undefined);
    ok(read.filter((record) => toolOf(record) === 'get_context').length >= 2, `${id} read twice`);
    for (const tool of CHANGES) {
      const refused = used.filter((record) => toolOf(record) === tool);
      const why = refused.map(({ outcome, code, reason }) => ({ outcome, code, reason }));
      equal(why.length, 2, `${id} tried ${tool} through FDC3 and by its name`);
      deepEqual(why[0], why[1], 'the records are the same');
      equal(why[0]?.code, 'permission_denied');
    }
  }
}

/** @param {AuditRecord} record */
function appOf(record) {
  return /** @type {{ id?: string } | undefined} */ (record['app'])?.id;
}

/** @param {AuditRecord} record */
function toolOf(record) {
  return /** @type {{ name?: string } | undefined} */ (record['tool'])?.name;
}

/**
 * Checks that neither agent is on a desk whose machine policy allows none.
 * @param {number} port
 * @param {number} pid
 * @param {Page} blotter
 */
async function keepOff(port, pid, blotter) {
  const apps = /** @type {{ appId: string }[]} */ (await call(blotter, 'list_apps'));
  deepEqual(
    apps.map(({ appId }) => appId),
    ['blotter', 'orders', 'chart'],
  );
  await rejects(connect({ appId: 'prices', desk: ID, timeout: 5_000 }));
  ok(!(await pages(port)).some(({ url }) => url.includes('app-assistant.')), 'it has no window');
  const records = auditRecords(pid).filter(({ type }) => type.startsWith('agent.'));
  deepEqual(
    records.map((record) => [record.type, appOf(record)]),
    [
      ['agent.rejected', 'assistant'],
      ['agent.rejected', 'helper'],
      ['agent.rejected', 'prices'],
      ['agent.rejected', 'claude'],
    ],
  );
}

/**
 * A desk with two agents in windows, of which `helper` may change things, and two outside it, of which
 * `claude` is an MCP client's. Its users sign in at `issuer`.
 * @param {string} issuer
 */
function manifest(issuer) {
  const agent = {
    interop: { userChannels: { listensFor: ['fdc3.instrument'] } },
    agent: { tools: ['find_apps', 'get_context'] },
  };
  const intents = { listensFor: { ViewOrders: { contexts: ['fdc3.instrument'] } } };
  const started = ['blotter', 'assistant', 'helper'].map((appId) => ({ appId }));
  const helper = {
    permissions: ['apps.launch', 'windows.manage'],
    interop: { userChannels: { broadcasts: ['fdc3.instrument'] } },
    agent: { tools: ['open_app', 'share_context', 'arrange_windows'] },
  };
  const viewChart = { listensFor: { ViewChart: { contexts: ['fdc3.instrument'] } } };
  const claude = {
    permissions: ['apps.launch', 'windows.manage'],
    interop: agent.interop,
    agent: { tools: ['find_apps', 'get_context', 'raise_intent'] },
  };
  return {
    platform: { id: ID, name: 'Agents test', startWorkspace: 'all' },
    auth: { issuer, clientId: 'desk', scopes: ['profile'] },
    apps: [
      { ...testApp('blotter'), permissions: ['apps.launch'], interop: { intents } },
      testApp('orders'),
      { ...testApp('assistant'), ...agent },
      { ...testApp('helper'), ...helper },
      { ...testApp('chart'), interop: { intents: viewChart } },
      { appId: 'prices', title: 'Prices', type: 'other', details: {}, ...agent },
      { appId: 'claude', title: 'Claude', type: 'other', details: {}, ...claude },
      { appId: 'feed', title: 'Feed', type: 'other', details: {} },
    ],
    modules: [],
    workspaces: [{ id: 'all', title: 'All', apps: started }],
  };
}
