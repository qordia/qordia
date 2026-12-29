// Pages of the real runtime that a test has fail: which of them loaded again, and having them fail.
import { equal, notEqual } from 'node:assert/strict';

import { evaluate, page, pages, poll } from './devtools.mjs';
import { webViewProcesses } from './launch.mjs';
import { powershell } from './programs.mjs';
import { answer, click } from './window.mjs';

/** @typedef {import('./devtools.mjs').Page} Page */

/**
 * The pages at `parts`, each marked, so that one loaded again is told from them.
 * @param {number} port
 * @param {string[]} parts
 */
export function mark(port, parts) {
  const marked = parts.map(async (part) => {
    const target = await page(port, part, 10_000);
    await evaluate(target, 'void (window.__old = true)');
    return target;
  });
  return Promise.all(marked);
}

/**
 * The page at `part`, which `mark` marked, was not loaded again.
 * @param {number} port
 * @param {string} part
 */
export async function goesOn(port, part) {
  equal(await evaluate(await page(port, part, 10_000), 'window.__old'), true, `${part} goes on`);
}

/**
 * Has `target`, the page of the window titled `title`, hang, and the user load it again.
 * @param {number} pid
 * @param {Page} target
 * @param {string} title
 */
export async function hang(pid, target, title) {
  await evaluate(target, 'void setTimeout(() => { for (;;); }, 100)');
  // WebView2 tells of no page that hangs while DevTools are connected to it, so not through them.
  click(pid, title);
  await answer(pid, `${title} is not responding`, 'Load again');
}

/**
 * Ends the WebView2 processes of the desk `id` that `which` names, and returns their ids.
 * @param {string} id
 * @param {string} which
 */
export function kill(id, which) {
  const killed = powershell(
    `${webViewProcesses(id)} | Where-Object { ${which} } |
       ForEach-Object { Stop-Process -Force -Id $_.ProcessId; $_.ProcessId }`,
  ).trim();
  notEqual(killed, '', 'no process was there to kill');
  return killed.split(/\s+/);
}

/**
 * The page at `part`, once it has loaded again and can call the desk.
 * @param {number} port
 * @param {string} part
 * @returns {Promise<Page>}
 */
export function back(port, part) {
  const fresh = "window.__old === undefined && typeof __QORDIA__ === 'object'";
  const find = async () => {
    const there = (await pages(port)).filter(({ url }) => url.includes(part));
    for (const target of there) {
      // One that has crashed does not answer, or goes away.
      if (await evaluate(target, fresh, 2_000).catch(() => false)) return target;
    }
    return undefined;
  };
  return poll(find, 60_000, `the page at ${part} did not come back`);
}
