// The gateway on a desk of `pnpm test:agents`: an agent in a window asks two models with their
// providers' SDKs, and an MCP server with its client, and one on Node.js asks a model. The replies
// stream. The desk signs in with a key that the user keeps, and neither the page, what it stores nor
// what passes between it and the runtime has the key. What the manifest or machine policy does not list
// gets no request, and nor does the target of a redirect. The user approves a server's tool as they do
// the desk's own. See docs/gateway.md.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

import Anthropic from '@anthropic-ai/sdk';
import { connectAgent } from '@qordia/node';
import { build } from 'esbuild';

import { auditFiles, auditRecords } from '../runtime/audit.mjs';
import { evaluate, openApp, page, until } from '../runtime/devtools.mjs';
import {
  RUNTIME,
  drive,
  forget,
  startingDesk,
  testApp,
  testPolicy,
  writeDesk,
} from '../runtime/launch.mjs';
import { record } from '../runtime/record.mjs';
import { APPROVAL, allow } from './approvals.mjs';
import { HALVES, KEY, serveModels } from './models.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {Awaited<ReturnType<typeof serveModels>>} Models */

const ID = 'gateway-test';
const DIR = 'target/agents/gateway';
const SAID = HALVES.join('');

/** Runs the desk of the gateway's agents, and then the same one under machine policy that narrows it. */
export async function gateway() {
  const models = await serveModels();
  const elsewhere = await serveModels();
  const desk = writeDesk(DIR, manifest(models.url));
  const script = await build({
    entryPoints: ['tools/agents/analyst.page.ts'],
    bundle: true,
    format: 'iife',
    write: false,
  });
  const page = `<!doctype html><title>Test</title><script>${script.outputFiles[0]?.text ?? ''}</script>`;
  writeFileSync(`${DIR}/analyst/index.html`, page.replaceAll(/<\/script>(?!$)/g, '<\\/script>'));
  forget(ID);
  try {
    equal(changeKey(desk, '--set-key', 'claude', KEY), 0);
    await drive(desk, `${DIR}/asked.log`, (port, pid) => asks(models, elsewhere.url, port, pid));
    deepEqual(elsewhere.asked, [], 'nothing went elsewhere');
    equal(changeKey(desk, '--remove-key', 'claude'), 0);
    const allowed = [`${models.url}/v1/`];
    const env = testPolicy(DIR, 'narrowed', { AllowedAgentEndpoints: allowed });
    await drive(desk, `${DIR}/narrowed.log`, (port, pid) => narrowed(models, port, pid), env);
  } finally {
    changeKey(desk, '--remove-key', 'claude');
    forget(ID);
    models.close();
    elsewhere.close();
  }
}

/**
 * Has the runtime change the key of `endpoint` on `desk` as `flag` says, and returns its exit code. It
 * opens no window, so a computer without a WebView2 that is new enough will do.
 * @param {string} desk
 * @param {string} flag
 * @param {string} endpoint
 * @param {string} [input]
 */
export function changeKey(desk, flag, endpoint, input = '') {
  const args = [flag, endpoint, '--manifest', desk];
  const env = { ...process.env, QORDIA_TEST_WEBVIEW2_MINIMUM: '999.0.0.0' };
  const { status, stderr } = spawnSync(RUNTIME, args, { input, encoding: 'utf8', env });
  ok(input === '' || !stderr.includes(input), 'it does not print the key');
  console.log(stderr.trim());
  return status;
}

/**
 * The page of the agent `analyst`, once its script has run.
 * @param {number} port
 */
async function openAnalyst(port) {
  const analyst = await openApp(port, 'app-analyst.');
  await until(analyst, "typeof refusalOf === 'function'", 20_000);
  return analyst;
}

/**
 * @param {Models} models
 * @param {string} elsewhere
 * @param {number} port
 * @param {number} pid
 */
async function asks(models, elsewhere, port, pid) {
  const analyst = await openAnalyst(port);
  const passed = await record(analyst);
  const { url } = models;

  await streams(models, analyst, 'askClaude', { output: 7, stopped: 'end_turn' });
  await streams(models, analyst, 'askLocal', { output: 5 });
  const [claude, local] = models.asked;
  equal(claude?.headers['x-api-key'], KEY);
  equal(claude.headers.authorization, undefined, 'the placeholder went nowhere');
  equal(claude.headers.origin, undefined);
  ok(claude.headers['anthropic-version'], 'what the SDK sends goes on');
  equal(local?.headers.authorization, undefined);

  const stored =
    'JSON.stringify([{ ...localStorage }, { ...sessionStorage }, document.cookie, document.documentElement.outerHTML])';
  ok(
    !(/** @type {string} */ (await evaluate(analyst, stored)).includes(KEY)),
    'the page has no key',
  );
  ok(passed().includes('callId'), 'what passed was recorded');
  ok(!passed().includes(KEY), 'the runtime sent the page no key');

  await tools(models, analyst, port);

  const before = models.asked.length;
  deepEqual(await refusal(analyst, `${elsewhere}/v1/messages`), [403, 'noEndpoint']);
  deepEqual(await refusal(analyst, `${url}/v2/messages`), [403, 'noEndpoint']);
  equal(models.asked.length, before);
  deepEqual(await refusal(analyst, `${url}/v1/moved`), ['TypeError']);
  deepEqual(
    models.asked.slice(before).map(({ path }) => path),
    ['/v1/moved'],
    'the redirect was not followed',
  );

  await outside(models, port);
  checkRecords(pid);
}

/**
 * How the desk refuses the page `analyst` a request to `url`, or the name of what it fails with.
 * @param {Page} analyst
 * @param {string} url
 * @param {object} [init]
 */
function refusal(analyst, url, init = {}) {
  return evaluate(analyst, `refusalOf(${JSON.stringify(url)}, ${JSON.stringify(init)})`);
}

/**
 * Has the page `analyst` run `ask`, and checks that it has the first half of the reply before the model
 * has sent the second, and in the end what `more` has.
 * @param {Models} models
 * @param {Page} analyst
 * @param {string} ask
 * @param {object} more
 */
async function streams(models, analyst, ask, more) {
  const reply = evaluate(analyst, `${ask}(${JSON.stringify(models.url)})`);
  await until(analyst, `heard() === ${JSON.stringify(HALVES[0])}`, 20_000);
  models.finish();
  deepEqual(await reply, { said: SAID, ...more });
}

/**
 * Has the page `analyst` use the tools of the MCP server, as its user allows it.
 * @param {Models} models
 * @param {Page} analyst
 * @param {number} port
 */
async function tools({ url, asked }, analyst, port) {
  const server = JSON.stringify(url);
  const use = (/** @type {string} */ name) =>
    evaluate(analyst, `useNotes(${server}, '${name}').catch((error) => String(error))`, 70_000);
  const calls = () => asked.filter(({ body }) => body.includes('"tools/call"')).length;
  deepEqual(await evaluate(analyst, `useNotes(${server})`), ['search', 'post', 'drop']);
  equal(await use('search'), 'search is done');
  ok(String(await use('drop')).includes('notListed'), 'the agent may not use it');
  equal(calls(), 1);

  const posting = use('post');
  await page(port, APPROVAL, 20_000);
  equal(calls(), 1, 'it waits for the user');
  await allow(port, 'analyst wants to use “post”, a tool of a server outside the desk');
  equal(await posting, 'post is done');
  equal(calls(), 2);

  const params = { name: 'post', arguments: {} };
  const init = {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'mcp-name': 'search' },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params }),
  };
  deepEqual(await refusal(analyst, `${url}/mcp`, init), [403, 'headerDiffers']);
  equal(calls(), 2);
}

/**
 * Has the agent `reporter`, a Node.js program, ask the model once the user lets it in.
 * @param {Models} models
 * @param {number} port
 */
async function outside(models, port) {
  const { gateway, close } = await connectAgent({ appId: 'reporter', desk: ID });
  try {
    const claude = new Anthropic({ apiKey: 'none', baseURL: models.url, fetch: gateway.fetch });
    const stream = claude.messages.stream({
      model: 'claude-opus-5-6',
      max_tokens: 64,
      messages: [{ role: 'user', content: 'What moved AAPL?' }],
    });
    stream.once('text', () => {
      models.finish();
    });
    await allow(port, 'Reporter wants to use your desk');
    equal(await stream.finalText(), SAID);
  } finally {
    await close();
  }
}

/**
 * Checks the records of what the agents asked, which hold none of what that was.
 * @param {number} pid
 */
function checkRecords(pid) {
  const records = auditRecords(pid);
  /** @typedef {{ app?: { id: string }, code?: string, endpoint?: { id: string, status?: number }, model?: Record<string, unknown>, tool?: { name: string } }} Outside */
  const of = (/** @type {string} */ type) =>
    /** @type {Outside[]} */ (records.filter((record) => record.type === type));
  const claude = { name: 'claude-opus-5-6', inputTokens: 11, outputTokens: 7 };
  deepEqual(
    of('model.called').map(({ app, endpoint, model, code }) => {
      const { name, inputTokens, outputTokens } = model ?? {};
      const used = { name, inputTokens, outputTokens };
      return [app?.id, endpoint?.id, endpoint?.status, used, code];
    }),
    [
      ['analyst', 'claude', 200, claude, undefined],
      ['analyst', 'local', 200, { name: 'llama3.2', inputTokens: 13, outputTokens: 5 }, undefined],
      [
        'analyst',
        'claude',
        307,
        { name: undefined, inputTokens: undefined, outputTokens: undefined },
        'permission_denied',
      ],
      ['reporter', 'claude', 200, claude, undefined],
    ],
  );
  deepEqual(
    of('agent.called').map(({ tool, endpoint, code }) => [tool?.name, endpoint?.status, code]),
    [
      ['notes__search', 200, undefined],
      ['notes__drop', undefined, 'permission_denied'],
      ['notes__post', 200, undefined],
    ],
  );
  const kept = auditFiles(pid).map((file) => readFileSync(file, 'utf8'));
  for (const secret of [KEY, 'What moved', HALVES[0] ?? '']) {
    ok(!kept.some((text) => text.includes(secret)), `no record has ${secret}`);
  }
}

/**
 * Checks the desk whose machine policy allows only `claude`, whose key the user has taken away.
 * @param {Models} models
 * @param {number} port
 * @param {number} pid
 */
async function narrowed({ url, asked }, port, pid) {
  const analyst = await openAnalyst(port);
  asked.length = 0;
  deepEqual(await refusal(analyst, `${url}/openai/v1/models`), [403, 'noEndpoint']);
  deepEqual(await refusal(analyst, `${url}/mcp`), [403, 'noEndpoint']);
  deepEqual(await refusal(analyst, `${url}/v1/models`), [403, 'noKey']);
  deepEqual(asked, []);
  const rejected = auditRecords(pid).filter(({ type }) => type === 'endpoint.rejected');
  equal(rejected.length, 2);
}

/**
 * A desk with an agent in a window and one outside it, whose endpoints are at `url`.
 * @param {string} url
 */
function manifest(url) {
  const none = { type: 'none' };
  const tools = { search: { risk: 'read' }, post: { risk: 'change' }, drop: { risk: 'change' } };
  const key = { type: 'key', header: 'x-api-key' };
  return {
    ...startingDesk(ID, 'Gateway test', ['analyst']),
    agents: {
      endpoints: [
        { id: 'claude', kind: 'model', url: `${url}/v1/`, auth: key },
        { id: 'local', kind: 'model', url: `${url}/openai/v1/`, auth: none },
        { id: 'notes', kind: 'mcp', url: `${url}/mcp`, auth: none, tools },
      ],
    },
    apps: [
      {
        ...testApp('analyst'),
        agent: {
          endpoints: ['claude', 'local', 'notes'],
          tools: ['notes__search', 'notes__post'],
        },
      },
      {
        appId: 'reporter',
        title: 'Reporter',
        type: 'other',
        details: {},
        agent: { endpoints: ['claude'], tools: [] },
      },
    ],
    modules: [],
  };
}
