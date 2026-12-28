// Qordia's copilot on the example desk, for `pnpm test:agents`: asked to open a chart for the instrument
// in the blotter, it opens the chart with that instrument, once the user allows it. It does so on a
// stand-in for Anthropic's API and on one for Ollama's, where only the manifest's endpoint differs, and
// its page reaches nothing but the desk.
//   `node tools/agents/copilot.mjs [ollama | anthropic]` does the same by hand, with the real model.
// Ollama needs `ollama pull qwen3:8b`. Anthropic needs a key, which it asks for.
import { equal, ok } from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { basename, resolve } from 'node:path';
import { text } from 'node:stream/consumers';
import { pathToFileURL } from 'node:url';

import { build as bundle } from 'esbuild';

import { auditRecords } from '../runtime/audit.mjs';
import { closed, evaluate, openApp, until } from '../runtime/devtools.mjs';
import { build, drive, forget } from '../runtime/launch.mjs';
import { listen } from '../runtime/programs.mjs';
import { APPROVAL, allow } from './approvals.mjs';
import { changeKey } from './gateway.mjs';
import { KEY, answerWith } from './models.mjs';

const ID = 'copilot-test';
const ID_BY_HAND = 'copilot-test-by-hand';
const DIR = 'target/agents/copilot';
/** Beside the example desk's own manifest, which names its pages from there. */
const DESK = resolve('examples/copilot-test.local.json');
const DESK_BY_HAND = resolve('examples/copilot-by-hand.local.json');
/** Not the one that the chart shows by itself. */
const TICKER = 'MSFT';
const QUESTION = 'Open a chart for the instrument in the blotter.';
/** What the stand-ins answer: they open the chart, and then say so. */
const TURNS = [
  {
    calls: [
      {
        name: 'open_app',
        input: { appId: 'chart', context: { type: 'fdc3.instrument', id: { ticker: TICKER } } },
      },
    ],
  },
  { text: `The chart shows ${TICKER}.` },
];
/** A real model may have to load first. */
const PATIENCE = 180_000;

/** @typedef {{ id: string, kind: string, url: string, auth: object, model: object }} Endpoint */
/** @typedef {'ollama' | 'anthropic'} Provider */

/**
 * The endpoint of Anthropic's model. That of Ollama's is the example desk's own.
 * @type {Endpoint}
 */
const ANTHROPIC = {
  id: 'anthropic',
  kind: 'model',
  url: 'https://api.anthropic.com/v1/',
  auth: { type: 'key', header: 'x-api-key' },
  model: { name: 'claude-opus-5-6', api: 'anthropic-messages' },
};

/** Runs the copilot on a stand-in for each model. */
export async function copilot() {
  const { scriptedModel } = /** @type {typeof import('../../packages/testing/src/model')} */ (
    await fromSource('packages/testing/src/model.ts')
  );
  for (const provider of /** @type {const} */ (['anthropic', 'ollama'])) {
    const model = await serveModel(scriptedModel(TURNS));
    writeExample(DESK, ID, provider, model.url);
    forget(ID);
    try {
      if (provider === 'anthropic') equal(changeKey(DESK, '--set-key', provider, KEY), 0);
      const test = async (/** @type {number} */ port, /** @type {number} */ pid) => {
        const page = await opensChart(port, pid);
        const [first] = model.requests.map((body) => JSON.stringify(body['messages']));
        ok(
          first !== undefined && /get_context[^]*the desk[^]*MSFT/.test(first),
          'it read the context',
        );
        await reachesNothing(page, model);
      };
      await drive(DESK, `${DIR}/${provider}.log`, test);
      if (provider === 'anthropic') equal(model.keys.at(-1), KEY);
    } finally {
      if (provider === 'anthropic') changeKey(DESK, '--remove-key', provider);
      forget(ID);
      model.close();
      rmSync(DESK, { force: true });
    }
  }
}

/**
 * What the TypeScript file `source` exports.
 * @param {string} source
 * @returns {Promise<unknown>}
 */
async function fromSource(source) {
  const outfile = resolve(DIR, `${basename(source, '.ts')}.mjs`);
  await bundle({
    entryPoints: [source],
    bundle: true,
    platform: 'node',
    format: 'esm',
    outfile,
  });
  return import(pathToFileURL(outfile).href);
}

/**
 * Serves `model` on this computer.
 * @param {import('../../packages/testing/src/model').ScriptedModel} model
 */
async function serveModel(model) {
  /** @type {unknown[]} */
  const keys = [];
  const server = createServer((request, response) => {
    void (async () => {
      const { method = '', url: path = '', headers } = request;
      keys.push(headers['x-api-key']);
      await answerWith(model, { method, path, headers, body: await text(request) }, response);
    })();
  });
  const url = `http://127.0.0.1:${String(await listen(server))}/v1/`;
  const close = () => {
    server.closeAllConnections();
    server.close();
  };
  return { url, keys, requests: model.requests, close };
}

/**
 * Writes the example desk to `file` as the desk `id`, whose copilot asks the model of `provider`, at `url`
 * if that is given.
 * @param {string} file
 * @param {string} id
 * @param {Provider} provider
 * @param {string} [url]
 */
function writeExample(file, id, provider, url) {
  mkdirSync(DIR, { recursive: true });
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync('examples/qordia.json', 'utf8'));
  const { agents, ...desk } =
    /** @type {{ platform: object, apps: { agent?: object }[], agents: { endpoints: [Endpoint] } }} */ (
      parsed
    );
  const endpoint = provider === 'anthropic' ? ANTHROPIC : agents.endpoints[0];
  const manifest = {
    ...desk,
    platform: { ...desk.platform, id },
    apps: desk.apps.map((app) =>
      app.agent ? { ...app, agent: { ...app.agent, endpoints: [endpoint.id] } } : app,
    ),
    agents: { endpoints: [{ ...endpoint, ...(url !== undefined && { url }) }] },
  };
  writeFileSync(file, JSON.stringify(manifest, null, 2));
}

/**
 * Has the user share an instrument from the blotter, ask the copilot for a chart of it, and allow that
 * once. Checks that a chart opens with it, and returns the copilot's page.
 * @param {number} port
 * @param {number} pid
 */
async function opensChart(port, pid) {
  const blotter = await openApp(port, 'app-blotter.');
  const chart = await openApp(port, 'app-chart.');
  const row = `[...document.querySelectorAll('#trades tr')].find((it) => it.cells[0].textContent === '${TICKER}')`;
  await until(blotter, `${row} !== undefined`, 20_000);
  await evaluate(blotter, `${row}.click()`);
  const shows = `document.querySelector('h1')?.textContent === '${TICKER}'`;
  await until(chart, shows, 20_000);
  await evaluate(chart, 'window.close()');

  await evaluate(blotter, "window.fdc3.open({ appId: 'copilot' }).then(() => undefined)");
  const copilot = await openApp(port, 'app-copilot.');
  await until(copilot, `document.querySelector('.strip b')?.textContent === '${TICKER}'`, 20_000);
  const ask = `const box = document.querySelector('textarea'); box.value = '${QUESTION}'; box.form.requestSubmit()`;
  await evaluate(copilot, `(() => { ${ask}; })()`);

  const answered = until(
    copilot,
    "document.querySelector('.box button').textContent === 'Ask'",
    2 * PATIENCE,
  ).then(async () => String(await evaluate(copilot, "document.querySelector('main').innerText")));
  const wants = /^Copilot wants (to open Chart|Chart to handle ViewChart)$/;
  await Promise.race([
    allow(port, wants, undefined, PATIENCE),
    answered.then((said) => {
      throw new Error(`the copilot asked for no chart. Its window says:\n${said}`);
    }),
  ]);
  const opened = await openApp(port, 'app-chart.', new Set([chart.id]));
  await until(opened, shows, 20_000);

  console.log((await answered).replaceAll(/^/gm, '  '));
  await closed(port, APPROVAL, 10_000);
  const approvals = auditRecords(pid).filter(({ type }) => type === 'approval.asked');
  equal(approvals.length, 1, 'the user is asked once');
  return copilot;
}

/**
 * Checks that the page of the copilot talks to the runtime as other pages do, and to nobody else, such as
 * the server of `model`.
 * @param {import('../runtime/devtools.mjs').Page} copilot
 * @param {{ url: string, requests: unknown[] }} model
 */
async function reachesNothing(copilot, { url, requests }) {
  const before = requests.length;
  const sent = `fetch('${url}chat/completions', { method: 'POST', body: '{}' }).then(() => 'sent', () => 'kept')`;
  equal(await evaluate(copilot, sent), 'kept');
  equal(requests.length, before);
  // Its rules must let Tauri's own requests through, or Tauri falls back to a slower way.
  const own =
    "performance.getEntriesByType('resource').some(({ name }) => name.startsWith('http://ipc.localhost/'))";
  ok(await evaluate(copilot, own), 'the page calls the runtime by its scheme');
}

/** The key for Anthropic that the user types, or nothing to keep the one that the desk by hand has. */
async function askForKey() {
  const { typed } = /** @type {typeof import('../../packages/cli/src/typed')} */ (
    await fromSource('packages/cli/src/typed.ts')
  );
  const entry = `agent:${ID_BY_HAND} ${new URL(ANTHROPIC.url).origin}`;
  const kept = spawnSync('cmdkey', ['/list'], { encoding: 'utf8' }).stdout.includes(entry);
  const orKept = kept ? ', or Enter for the one that you gave before' : '';
  const key = (await typed(`Key for Anthropic${orKept}: `)).trim();
  if (key === '' && !kept) {
    console.error('The desk has no key for Anthropic, and none was given.');
    process.exit(2);
  }
  return key;
}

/**
 * Runs the copilot on the real model of `provider`. Its desk keeps its key from one run to the next.
 * @param {string} provider
 */
async function byHand(provider) {
  if (provider !== 'anthropic' && provider !== 'ollama') {
    console.error('Usage: node tools/agents/copilot.mjs [ollama | anthropic]');
    process.exit(2);
  }
  writeExample(DESK_BY_HAND, ID_BY_HAND, provider);
  const key = provider === 'anthropic' ? await askForKey() : '';
  build();
  if (key !== '') equal(changeKey(DESK_BY_HAND, '--set-key', provider, key), 0);
  const test = async (/** @type {number} */ port, /** @type {number} */ pid) => {
    await opensChart(port, pid);
  };
  await drive(DESK_BY_HAND, `${DIR}/by-hand.log`, test);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  await byHand(process.argv[2] ?? 'ollama');
}
