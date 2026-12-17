// Runs one pack of the conformance suite's tests in Node.js, as the app `Conformance1` on the desk's
// local bridge, and writes their results to a file: `node in-node.mjs <pack> <file>`. Started by
// `runInNode` in bridge.mjs, once for each pack.
import { writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { pathToFileURL } from 'node:url';

import { connect } from '@qordia/node';

import { SUITE, TESTS } from './suite.mjs';

/** @typedef {import('./bridge.mjs').Result} Result */
/** @typedef {Record<string, (() => Promise<unknown>)[]>} Packs */
/**
 * The parts of the suite's mocha that this uses.
 * @typedef {{ fullTitle(): string }} Test
 * @typedef {{ on(event: 'pass' | 'fail' | 'end', listener: (test: Test, error: unknown) => void): Runner }} Runner
 * @typedef {{ suite: { emit(event: string, ...args: unknown[]): boolean }, run(): Runner }} Mocha
 * @typedef {new (options: { timeout: number, reporter: string }) => Mocha} MochaClass
 */

const [pack = '', file = ''] = process.argv.slice(2);
const desk = await connect({ appId: 'Conformance1', timeout: 60_000 });
// The basic tests use the global `fdc3`, and the others `window.crypto` and `window.setTimeout`.
Object.assign(globalThis, { window: globalThis, fdc3: desk.fdc3 });
/** @type {unknown} */
const required = createRequire(resolve(SUITE, 'package.json'))('mocha');
const { Mocha } = /** @type {{ Mocha: MochaClass }} */ (required);
/** @type {unknown} */
const imported = await import(pathToFileURL(TESTS).href);
const tests =
  /** @type {{ allTests: Packs, allManualTests: Packs, constants: { TestTimeout: number } }} */ (
    imported
  );
const mocha = new Mocha({ timeout: tests.constants.TestTimeout, reporter: 'dot' });
// Gives the tests `describe`, `it` and the hooks, as mocha does for each file it loads.
mocha.suite.emit('pre-require', globalThis, '', mocha);
const suites = tests.allTests[pack] ?? tests.allManualTests[pack];
if (suites === undefined) {
  throw new Error(`the suite has no pack ${pack}`);
}
for (const suite of suites) {
  await suite();
}
// Some add their tests once `getAgent()` resolves, inside an async `describe` that mocha does not
// wait for. Here it resolves at once, so they have by the time a timer runs.
await sleep(0);
/** @type {Result[]} */
const results = [];
const runner = mocha.run();
runner.on('pass', (test) => results.push({ test: test.fullTitle(), ok: true }));
runner.on('fail', (test, error) => {
  const { message } = /** @type {{ message?: unknown }} */ (error ?? {});
  results.push({ test: test.fullTitle(), ok: false, error: String(message ?? error) });
});
await new Promise((ended) => runner.on('end', ended));
writeFileSync(file, JSON.stringify(results));
await desk.close();
// Mock apps' listeners and the suite's timers may still be waiting.
process.exit(0);
