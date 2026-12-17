// The conformance suite over the desk's local bridge: its tests run in Node.js, as the app
// `Conformance1` of `type` `other` on `@qordia/node`, while its mock apps open in windows as before.
// The tests are the suite's own, bundled unchanged; only `getAgent` differs. See docs/conformance.md.
import { spawn } from 'node:child_process';
import { readFileSync, rmSync } from 'node:fs';

import { build } from 'esbuild';

import { run } from '../runtime/programs.mjs';
import { DIR, SUITE, TESTS } from './suite.mjs';
const AGENT = 'qordia-agent';
/**
 * `@finos/fdc3` as the tests see it: all of it, but `getAgent`, which in a window finds the desktop
 * agent, gives the one the test process joined the desk with over the bridge.
 */
const AGENT_MODULE = `export * from '@finos/fdc3';
export const getAgent = () => Promise.resolve(globalThis.fdc3);`;

/**
 * Bundles the suite's tests for Node.js, with the packages they import left to the suite's, and
 * builds `@qordia/node`, which they run on.
 */
export async function buildNodeTests() {
  run('pnpm', ['--filter', '@qordia/node...', 'build'], '.');
  await build({
    stdin: {
      contents: `export { allTests, allManualTests } from './src/test/testSuite';
export { default as constants } from './src/constants';`,
      resolveDir: SUITE,
      loader: 'ts',
    },
    bundle: true,
    platform: 'node',
    format: 'esm',
    target: 'node22',
    outfile: TESTS,
    packages: 'external',
    logLevel: 'warning',
    plugins: [
      {
        name: AGENT,
        setup(bundler) {
          bundler.onResolve({ filter: /^@finos\/fdc3$/ }, ({ namespace }) =>
            namespace === AGENT
              ? { path: '@finos/fdc3', external: true }
              : { path: AGENT, namespace: AGENT },
          );
          bundler.onLoad({ filter: /.*/, namespace: AGENT }, () => ({
            contents: AGENT_MODULE,
            resolveDir: SUITE,
          }));
        },
      },
    ],
  });
}

/** @typedef {{ test: string, ok: boolean, error?: string }} Result */

/**
 * Runs the pack `pack` of the suite's tests in a Node.js process of its own, a new instance of
 * `Conformance1`, as the page of the app runs one pack per load. Fails after `timeout` ms.
 * @param {string} pack
 * @param {number} timeout
 * @returns {Promise<Result[]>}
 */
export async function runInNode(pack, timeout) {
  const results = `${DIR}/node-results.json`;
  rmSync(results, { force: true });
  const child = spawn(process.execPath, ['tools/conformance/in-node.mjs', pack, results], {
    stdio: 'inherit',
    timeout,
  });
  /** @type {Promise<[number | null, string | null]>} */
  const exited = new Promise((resolve) => {
    child.once('exit', (code, signal) => {
      resolve([code, signal]);
    });
  });
  const [code, signal] = await exited;
  if (signal !== null) {
    throw new Error(`the tests of ${pack} did not end within ${String(timeout / 1000)} s`);
  }
  if (code !== 0) {
    throw new Error(`the tests of ${pack} ended with exit code ${String(code)}`);
  }
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(results, 'utf8'));
  return /** @type {Result[]} */ (parsed);
}
