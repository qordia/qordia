// Has axe check a page, for the tests of the real runtime and of the modules' gallery.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

import { evaluate } from '../runtime/devtools.mjs';

/** @typedef {import('axe-core').Result} Problem */

const AXE = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');
const OPTIONS = {
  runOnly: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'],
  resultTypes: ['violations'],
};

/**
 * Checks `page` against WCAG 2.2 A and AA, as far as a program can. Prints each problem, under
 * `title`, and answers how many there are.
 * @param {import('../runtime/devtools.mjs').Page} page
 * @param {string} title
 */
export async function problems(page, title) {
  const run = `axe.run(${JSON.stringify(OPTIONS)}).then(({ violations }) => violations)`;
  const found = /** @type {Problem[]} */ (await evaluate(page, `${AXE}; ${run}`, 60_000));
  for (const { id, impact, help, nodes } of found) {
    console.error(`${title}: ${help} (${id}, ${String(impact)})`);
    for (const { html, failureSummary = '' } of nodes) {
      console.error(`  ${html}\n  ${failureSummary.replaceAll('\n', '\n  ')}`);
    }
  }
  return found.length;
}
