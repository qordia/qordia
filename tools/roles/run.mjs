// `pnpm test:roles`: checks in the real runtime that a user without a role does not find in the
// launcher what is for that role, an app and a team layout, and that `@qordia/storage-server`
// refuses them that layout. An admin publishes the layouts from their own desk. A trader who starts
// the desk again is still one, until the provider says otherwise. Windows only for now.
import { deepEqual, equal, ok } from 'node:assert/strict';

import { toSegment } from '@qordia/protocol/storage';

import { auditRecords } from '../runtime/audit.mjs';
import { call, evaluate, invoke, openApp, poll } from '../runtime/devtools.mjs';
import { build, forget, holdsSecrets, testApp } from '../runtime/launch.mjs';
import { stopAll } from '../runtime/programs.mjs';
import { serveUsers } from '../state/users.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

const ID = 'roles-test';
/** The groups of each user: an admin, a trader and one who is neither. */
const GROUPS = /** @type {Record<string, string[]>} */ ({
  dana: ['g-desk-team'],
  trent: ['g-traders'],
  olly: ['g-operations'],
});
/** How long the desk may take to sync, in ms. */
const SYNCED = 30_000;

build();
/**
 * What to stop at the end, the last started first.
 * @type {(() => unknown)[]}
 */
const stops = [];
try {
  const { again, as, service } = await serveUsers({
    id: ID,
    groups: (user) => GROUPS[user] ?? [],
    manifest,
    stops,
  });
  await as('dana', publish);
  await as('trent', (port) => finds(port, ['blotter', 'limits', 'Everyone', 'Traders']));
  // The desk's own token, so that the service answers as it would any program of the user's.
  const trader = service.requests.at(-1)?.authorization ?? '';
  if (holdsSecrets()) {
    // Signed in from the last run, with the groups that the provider has for the user now.
    await again((port) => finds(port, ['blotter', 'limits', 'Everyone', 'Traders']));
    GROUPS['trent'] = ['g-operations'];
    await again((port) => finds(port, ['blotter', 'Everyone']));
  } else {
    console.warn('NOT CHECKED: a user who starts the desk again, as this logon keeps no secrets.');
  }
  await as('olly', (port) => finds(port, ['blotter', 'Everyone']));
  const other = service.requests.at(-1)?.authorization ?? '';
  equal(await status(service.direct, trader), 200);
  equal(await status(service.direct, other), 403);
  console.log('Roles: all checks passed.');
} finally {
  await stopAll(stops);
  forget(ID);
}

/**
 * Publishes a layout for everyone and one for traders, as an admin.
 * @param {number} port
 * @param {number} pid
 */
async function publish(port, pid) {
  const blotter = await openApp(port, 'app-blotter');
  for (const [name, options] of Object.entries({ Everyone: {}, Traders: { role: 'trader' } })) {
    await call(blotter, 'save_workspace', { name });
    await call(blotter, 'publish_workspace', { name, ...options });
  }
  const published = auditRecords(pid).filter(({ type }) => type === 'workspace.published');
  deepEqual(
    published.map(({ workspace }) => workspace),
    [{ name: 'Everyone' }, { name: 'Traders', role: 'trader' }],
  );
}

/**
 * Checks that the launcher lists `titles`, that it can save a workspace, and nothing else: the
 * team's layouts are not the user's to delete.
 * @param {number} port
 * @param {string[]} titles
 */
async function finds(port, titles) {
  await openApp(port, 'app-blotter');
  const launcher = await openApp(port, 'module-qordia-launcher');
  const listed = `[...document.querySelectorAll('.q-launcher-results button')]
    .map((button) => button.firstElementChild?.textContent ?? button.textContent)`;
  // The team's layouts come with the first sync.
  const check = async () => {
    await evaluate(launcher, invoke('run_command', { command: 'qordia.launcher.show' }));
    const found = /** @type {string[]} */ (await evaluate(launcher, listed));
    return found.includes('Everyone') ? found : undefined;
  };
  const found = await poll(check, SYNCED, 'the launcher did not list the layout for everyone');
  deepEqual(found.sort(), [...titles, 'Save as a workspace…'].sort());
}

/**
 * The status of the answer to a program with the token in `authorization` that asks the service at
 * `url` for the layouts for traders.
 * @param {string} url
 * @param {string} authorization
 */
async function status(url, authorization) {
  ok(authorization.startsWith('Bearer '), 'the desk sent the service a token');
  const at = `${url}/v1/${toSegment(ID)}/team/workspace?role=trader`;
  const answer = await fetch(at, { headers: { authorization } });
  return answer.status;
}

/**
 * A desk with an app for everyone and one for traders, whose users sign in at `issuer`.
 * @param {string} issuer
 */
function manifest(issuer) {
  const blotter = {
    ...testApp('blotter'),
    permissions: ['workspaces.manage', 'workspaces.publish'],
  };
  const limits = { ...testApp('limits'), roles: ['trader'] };
  const grants = { trader: ['g-traders'], 'desk-admin': ['g-desk-team'] };
  return {
    platform: { id: ID, name: 'Roles test', startWorkspace: 'all' },
    auth: {
      issuer,
      clientId: 'desk',
      scopes: ['profile', 'state'],
      roles: { claim: 'groups', grants, admins: ['desk-admin'] },
    },
    apps: [blotter, limits],
    modules: [{ source: '@qordia/launcher' }],
    workspaces: [{ id: 'all', title: 'All', apps: [{ appId: 'blotter' }] }],
  };
}
