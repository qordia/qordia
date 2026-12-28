// What the user is asked as an agent of `pnpm test:agents` changes something: the runtime's own
// window says what it wants, takes no keyboard, and only a click in it answers. Each answer, and
// closing the window, is in the audit file. The tray lists what the agent did, and stops it.
import { deepEqual, equal, match, ok, rejects } from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';

import { auditRecords } from '../runtime/audit.mjs';
import {
  call,
  closed,
  evaluate,
  invoke,
  openApp,
  page,
  pages,
  sendKey,
  until,
} from '../runtime/devtools.mjs';
import { closeWindow, hasKeyboard, openTray, pickInTray, trayItems } from '../runtime/window.mjs';
import { SIGN_IN_PAGE, clickSignIn } from '../sign-in/serve.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

/** The part of the address that only the page of an approval has. */
export const APPROVAL = '/approval/';
const TITLE = 'helper asks for your approval';
const INSTRUMENT = { type: 'fdc3.instrument', id: { ticker: 'AAPL' } };

/**
 * Has the agent `helper` change the desk, as the user allows it, denies it and closes the window.
 * @param {number} port
 * @param {number} pid
 * @param {Page} blotter
 */
export async function approvals(port, pid, blotter) {
  const helper = await openApp(port, 'app-helper.');
  const open = () => use(helper, 'open_app', { appId: 'orders' });

  const allowed = open();
  const asked = await page(port, APPROVAL, 20_000);
  await saysWhatItWants(asked, pid);
  await onlyItAnswers(asked, port, blotter);
  await answer(asked, 'once');
  await openApp(port, 'app-orders.');
  const { appIdentifier } =
    /** @type {{ appIdentifier: { appId: string, instanceId: string } }} */ (await allowed);
  equal(appIdentifier.appId, 'orders');
  ok(appIdentifier.instanceId, 'the agent knows which window it opened');
  await closed(port, APPROVAL, 10_000);

  const share = { context: INSTRUMENT, channelId: 'fdc3.channel.1' };
  const denied = use(helper, 'share_context', share);
  await answer(await page(port, APPROVAL, 20_000), 'deny');
  deepEqual(await denied, { code: 'permission_denied', reason: 'denied' });
  await closed(port, APPROVAL, 10_000);

  const left = open();
  await page(port, APPROVAL, 20_000);
  closeWindow(pid, TITLE);
  deepEqual(await left, { code: 'permission_denied', reason: 'closed' });

  await marks(port, pid, helper, blotter);
  checkRecords(pid);
  await stops(port, pid, helper);
}

/**
 * What `tool` gives `agent`, or its refusal, however long the user takes.
 * @param {Page} agent
 * @param {string} name
 * @param {Record<string, unknown>} input
 */
async function use(agent, name, input) {
  const refusal = '({ code, details }) => ({ code, reason: details.reason })';
  const used = `${invoke('call_tool', { name, input })}.catch(${refusal})`;
  return evaluate(agent, used, 70_000);
}

/**
 * Checks what the approval `asked` shows, and that its window opened in sight without the keyboard.
 * @param {Page} asked
 * @param {number} pid
 */
async function saysWhatItWants(asked, pid) {
  const shown = /** @type {{ title: string, wants: string, links: string[], focus: boolean }} */ (
    await evaluate(
      asked,
      `({ title: document.title, wants: document.querySelector('h1').textContent,
          links: [...document.links].map((it) => it.textContent), focus: document.hasFocus() })`,
    )
  );
  deepEqual(shown, {
    title: TITLE,
    wants: 'helper wants to open orders',
    links: ['Deny', 'Allow once', 'Allow until sign-out'],
    focus: false,
  });
  ok(!hasKeyboard(pid, TITLE), 'its window is in sight, and the user works on');
}

/**
 * Checks that no other page answers the approval `asked`, nor Enter in another window.
 * @param {Page} asked
 * @param {number} port
 * @param {Page} blotter
 */
async function onlyItAnswers(asked, port, blotter) {
  const enter = { key: 'Enter', code: 'Enter', windowsVirtualKeyCode: 13, text: '\r' };
  await sendKey(blotter, { type: 'keyDown', ...enter });
  await sendKey(blotter, { type: 'keyUp', ...enter });
  const theirs = `${asked.url}/once`;
  await rejects(
    evaluate(blotter, `fetch(${JSON.stringify(theirs)})`),
    'another page reads nothing',
  );
  await evaluate(blotter, `void window.open(${JSON.stringify(theirs)})`);
  await evaluate(blotter, `void (location.href = ${JSON.stringify(theirs)})`);
  await sleep(500);
  const waits = (await pages(port)).filter(({ url }) => url.includes(APPROVAL));
  deepEqual(
    waits.map(({ url }) => url),
    [asked.url],
  );
  ok(blotter.url !== theirs && (await evaluate(blotter, 'location.href')) === blotter.url);
}

/**
 * Clicks the link of `answer` in the approval `asked`, once its window has been still for a second.
 * @param {Page} asked
 * @param {string} answer
 */
export async function answer(asked, answer) {
  await sleep(1_500);
  await evaluate(asked, `void document.querySelector('a[href$="/${answer}"]').click()`);
}

/**
 * Allows what the desk asks its user for once, which `wants` is or matches, within `timeout` ms. The next
 * question opens as soon as one is answered, so this passes over the pages `answered`, by their ids, and
 * adds its own.
 * @param {number} port
 * @param {string | RegExp} wants
 * @param {Set<string>} [answered]
 * @param {number} [timeout]
 */
export async function allow(port, wants, answered = new Set(), timeout = 20_000) {
  const asked = await page(port, APPROVAL, timeout, answered);
  answered.add(asked.id);
  const title = "document.querySelector('h1')?.textContent";
  await until(asked, `${title} !== undefined`, 10_000);
  const said = String(await evaluate(asked, title));
  if (typeof wants === 'string') equal(said, wants);
  else match(said, wants);
  await answer(asked, 'once');
}

/**
 * Checks that a window the agent `helper` moves says so in its title.
 * @param {number} port
 * @param {number} pid
 * @param {Page} helper
 * @param {Page} blotter
 */
async function marks(port, pid, helper, blotter) {
  const { instanceId } = /** @type {{ instanceId: string }} */ (
    await call(blotter, 'current_window')
  );
  const moved = use(helper, 'arrange_windows', { instanceId, action: 'move', x: 40, y: 40 });
  await answer(await page(port, APPROVAL, 20_000), 'until-sign-out');
  await moved;
  await use(helper, 'arrange_windows', { instanceId, action: 'move', x: 60, y: 60 });
  // Which needs a window with that title.
  hasKeyboard(pid, 'blotter (changed by helper)');
}

/**
 * Checks the records of what the agent asked for and what the user answered.
 * @param {number} pid
 */
function checkRecords(pid) {
  /** @typedef {{ type: string, approval?: { id: string, answer?: string }, tool?: { name: string } }} Approval */
  const records = /** @type {Approval[]} */ (/** @type {unknown} */ (auditRecords(pid)));
  const of = (/** @type {string} */ type) => records.filter((record) => record.type === type);
  const answered = of('approval.answered');
  deepEqual(
    answered.map(({ tool, approval }) => [tool?.name, approval?.answer]),
    [
      ['open_app', 'allowedOnce'],
      ['share_context', 'denied'],
      ['open_app', 'closed'],
      ['arrange_windows', 'allowedUntilSignOut'],
    ],
  );
  const ids = (/** @type {Approval[]} */ of) => of.map(({ approval }) => approval?.id);
  deepEqual(ids(of('approval.asked')), ids(answered));
  equal(of('agent.called').length, 5, 'each use has a record, with or without an approval');
}

/**
 * Checks that the tray's open menu says what the agent `helper` does as it does it, and that a stopped
 * agent leaves the desk, and does not come back as the user signs in again.
 * @param {number} port
 * @param {number} pid
 * @param {Page} helper
 */
async function stops(port, pid, helper) {
  // Without the time that an action's line starts with, which each computer writes its own way.
  const of = (/** @type {string[]} */ items) =>
    items.flatMap((item) => item.split('Agents > helper > ')[1]?.split('  ').at(-1) ?? []);
  const before = ['arrange_windows: allowed', 'arrange_windows: allowed', 'open_app: refused'];
  // An agent's third action makes the menu anew, which would close it.
  await sleep(1_000);
  deepEqual(of(await openTray(pid)), [...before, 'Stop helper']);
  await use(helper, 'find_apps', {});
  await sleep(1_000);
  deepEqual(of(trayItems(pid)), ['find_apps: refused', ...before.slice(0, 2), 'Stop helper']);

  pickInTray(pid, 'Agents > helper > Stop helper');
  await closed(port, 'app-helper.', 20_000);
  const items = await openTray(pid);
  ok(
    items.some((item) => item.startsWith('Agents > helper (stopped)')),
    items.join(', '),
  );

  pickInTray(pid, 'Sign out');
  await clickSignIn(await page(port, SIGN_IN_PAGE, 60_000));
  await openApp(port, 'app-blotter.');
  await openApp(port, 'app-assistant.');
  ok(!(await pages(port)).some(({ url }) => url.includes('app-helper.')), 'it stays off the desk');
  const interrupted = auditRecords(pid).filter(({ type }) => type === 'agent.interrupted');
  equal(interrupted.length, 1);
}
