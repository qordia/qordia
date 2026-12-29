// The second half of `pnpm test:windows`: a workspace that one user publishes opens for another with its
// group and its maximised window. So do one that an older runtime saved, and one with an app that the
// desk no longer has. It needs no pointer. Windows only.
import { deepEqual } from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';

import { namespace } from '@qordia/storage-provider-kit';

import { call, info, openApp, poll, restoreWorkspace } from '../runtime/devtools.mjs';
import { build, forget, testApp } from '../runtime/launch.mjs';
import { stopAll } from '../runtime/programs.mjs';
import { pickInMenu, show } from '../runtime/window.mjs';
import { serveUsers } from '../state/users.mjs';
import { areBack, settled } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('@qordia/storage-provider-kit').StorageProvider} StorageProvider */
/** @typedef {import('../runtime/devtools.mjs').WindowInfo} WindowInfo */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */
/** @typedef {{ instanceId: string, appId: string, maximised?: boolean }} SavedWindow */
/** @typedef {{ schemaVersion: number, windows: SavedWindow[], snapped?: string[][], tabs?: unknown[] }} Layout */

const ID = 'windows-team-test';
const APPS = ['a', 'b', 'c'];
/** The names of the workspaces: as it was saved, as version 1 has it, and with an app that is gone. */
const [TEAM, OLD, GONE] = ['Team', 'Old', 'Gone'];

build();
/**
 * What to stop at the end, the last started first.
 * @type {(() => unknown)[]}
 */
const stops = [];
try {
  const groups = (/** @type {string} */ user) => (user === 'dana' ? ['g-desk-team'] : []);
  const { as, provider } = await serveUsers({ id: ID, groups, manifest, stops });
  await as('dana', publish);
  await change(provider, OLD, (layout) => {
    layout.schemaVersion = 1;
    delete layout.snapped;
    delete layout.tabs;
    for (const window of layout.windows) delete window.maximised;
  });
  await change(provider, GONE, (layout) => {
    for (const window of layout.windows) if (window.appId === 'b') window.appId = 'gone';
  });
  await as('trent', (port, pid) => withPointer(pid, (pointer) => open(pointer, port)));
  console.log(
    "windows: a team's workspace opens as it was, and so do an older one and one short of an app",
  );
} finally {
  await stopAll(stops);
  forget(ID);
}

/**
 * Snaps `b` to `a`, maximises `c`, and publishes that under each name.
 * @param {number} port
 * @param {number} pid
 */
async function publish(port, pid) {
  const a = await openApp(port, 'app-a.');
  await openApp(port, 'app-b.');
  await openApp(port, 'app-c.');
  await pickInMenu(pid, 'b', 'Sna&p to > a > To its &right');
  await poll(
    async () => (await info(a)).snapped.length === 1 || undefined,
    10_000,
    'b did not snap',
  );
  await show(pid, 'c', 'maximised');
  // The desk hears of a window's place within a moment.
  await sleep(500);
  for (const name of [TEAM, OLD, GONE]) {
    await call(a, 'save_workspace', { name });
    await call(a, 'publish_workspace', { name });
  }
}

/**
 * Changes the team's workspace `name` that `provider` holds.
 * @param {StorageProvider} provider
 * @param {string} name
 * @param {(layout: Layout) => void} edit
 */
async function change(provider, name, edit) {
  const place = namespace(ID, 'team', 'workspace');
  const stored = await provider.get(place, name);
  if (stored === null) throw new Error(`the service has no ${name} of the team's`);
  /** @type {unknown} */
  const parsed = JSON.parse(stored.document);
  edit(/** @type {{ value: Layout }} */ (parsed).value);
  await provider.put(place, name, JSON.stringify(parsed), stored.etag);
}

/**
 * Opens each of the three workspaces.
 * @param {Pointer} pointer
 * @param {number} port
 */
async function open(pointer, port) {
  await opens(port, TEAM, ['a with b', 'b with a', 'c']);
  await pointer.becomes('c', 'maximised');
  const were = await settled(pointer, ['a', 'b']);
  const [a, b] = were;
  deepEqual([b?.left, b?.top], [a?.right, a?.top], 'the two touch');
  await opens(port, OLD, ['a', 'b', 'c']);
  areBack(await settled(pointer, ['a', 'b']), were);
  await opens(port, GONE, ['a', 'c']);
}

/**
 * Restores the workspace `name`, which then has `windows`: each by its title, with those that it is
 * snapped to.
 * @param {number} port
 * @param {string} name
 * @param {string[]} windows
 */
async function opens(port, name, windows) {
  const before = await openApp(port, 'app-a.');
  // The team's workspaces come with the first sync.
  const listed = async () => {
    const all = /** @type {{ name: string }[]} */ (await call(before, 'list_workspaces'));
    return all.some((one) => one.name === name) || undefined;
  };
  await poll(listed, 30_000, `${name} did not come`);
  await restoreWorkspace(before, name);
  const a = await openApp(port, 'app-a.', new Set([before.id]));
  // The desk lists a window once the host has reported it, a moment after its page can ask.
  const every = async () => {
    const all = /** @type {WindowInfo[]} */ (await call(a, 'list_windows'));
    return all.length === windows.length ? all : undefined;
  };
  const all = await poll(every, 10_000, `${name} did not open ${String(windows.length)} windows`);
  const titled = new Map(all.map(({ instanceId, title }) => [instanceId, title]));
  const said = all.map(({ title, snapped }) =>
    [title, ...snapped.map((id) => titled.get(id) ?? id)].join(' with '),
  );
  deepEqual(said.sort(), windows, name);
}

/**
 * A desk of three apps, whose users sign in at `issuer`.
 * @param {string} issuer
 */
function manifest(issuer) {
  const permissions = ['windows.manage', 'workspaces.manage', 'workspaces.publish'];
  return {
    platform: { id: ID, name: 'Windows team test', startWorkspace: 'all' },
    auth: {
      issuer,
      clientId: 'desk',
      scopes: ['profile', 'state'],
      roles: { claim: 'groups', grants: { admin: ['g-desk-team'] }, admins: ['admin'] },
    },
    apps: APPS.map((appId) => ({ ...testApp(appId), permissions })),
    workspaces: [{ id: 'all', title: 'All', apps: APPS.map((appId) => ({ appId })) }],
  };
}
