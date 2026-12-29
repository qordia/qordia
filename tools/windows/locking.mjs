// The fifth part of `pnpm test:windows`: a desk whose apps share a frame opens another workspace, locks,
// opens again and signs out, and shows no window meanwhile that is not to show. Windows only.
import { deepEqual, equal } from 'node:assert/strict';

import {
  call,
  closed,
  evaluate,
  info,
  invoke,
  openApp,
  page as pageAt,
  poll,
  restoreWorkspace,
} from '../runtime/devtools.mjs';
import { build, drive, forget, startingDesk, writeDesk } from '../runtime/launch.mjs';
import { SIGN_IN_PAGE, clickSignIn, serveSignIn } from '../sign-in/serve.mjs';
import { signIn } from '../sign-in/user.mjs';
import { become } from './desk.mjs';
import { withPointer } from './pointer.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */
/** @typedef {import('./pointer.mjs').Pointer} Pointer */

const ID = 'windows-locking-test';
const DIR = `target/${ID}`;
const TABS = 'Tabs';

/** Whether the provider knows the user. */
let known = true;

build();
forget(ID);
const { issuer, env, close } = await serveSignIn((url) => signIn(url, 'alice'), {
  knows: () => known,
});
const starting = startingDesk(ID, 'Windows locking test', ['a', 'b']);
const scopes = ['profile', 'trades.read', 'prices.read'];
const permissions = ['auth.signOut', 'windows.manage', 'workspaces.manage'];
const manifest = {
  ...starting,
  auth: { issuer, clientId: 'desk', scopes },
  apps: starting.apps.map((app) => ({ ...app, permissions, auth: { scopes } })),
};
try {
  await drive(
    writeDesk(DIR, manifest),
    `${DIR}/runtime.log`,
    async (port, pid) => {
      await clickSignIn(await pageAt(port, SIGN_IN_PAGE, 30_000));
      await withPointer(pid, (pointer) => test(pointer, port));
    },
    env,
  );
  console.log('windows: tabs show no window as the desk locks, opens or signs out');
} finally {
  close();
  forget(ID);
}

/**
 * @param {Pointer} pointer
 * @param {number} port
 */
async function test(pointer, port) {
  const first = { a: await openApp(port, 'app-a.'), b: await openApp(port, 'app-b.') };
  const [ours, theirs] = [await info(first.a), await info(first.b)];
  await call(first.a, 'tab_window', { instanceId: theirs.instanceId, onto: ours.instanceId });
  await become(first.a, 'tabs', { a: 2, b: 2 });
  await become(first.a, 'shown', { a: false, b: true });
  await call(first.a, 'save_workspace', { name: TABS });

  // The frame goes, and the one of the workspace comes.
  await pointer.ask('Observe', pointer.pid);
  await restoreWorkspace(first.a, TABS);
  const a = await openApp(port, 'app-a.', new Set([first.a.id]));
  await openApp(port, 'app-b.', new Set([first.b.id]));
  await become(a, 'shown', { a: false, b: true });
  await pointer.becomes('b', '');
  // The frame may stay for the tabs that come.
  deepEqual(new Set(await observed(pointer)), new Set(['b']), 'as the workspace opened');

  await pointer.ask('Observe', pointer.pid);
  known = false;
  const refused = `${invoke('get_token', { scopes: ['prices.read'] })}.catch((error) => error.code)`;
  equal(await evaluate(a, refused), 'unauthenticated');
  const asks = await pageAt(port, SIGN_IN_PAGE, 10_000);
  const isAway = async () => (await pointer.of('Shows', 'b')) === 'False' || undefined;
  await poll(isAway, 10_000, 'b still shows');
  known = true;
  await clickSignIn(asks);
  await pointer.becomes('b', '');
  await become(a, 'shown', { a: false, b: true });
  deepEqual(await observed(pointer), ['b'], 'as the desk locked and opened');

  await pointer.ask('Observe', pointer.pid);
  await call(a, 'sign_out');
  await closed(port, '//app-', 10_000);
  await pageAt(port, SIGN_IN_PAGE, 10_000);
  deepEqual(await observed(pointer), ['b'], 'as the user signed out');
}

/**
 * The titles of the apps' windows that showed at any moment since `Observe`, one for each window.
 * @param {Pointer} pointer
 */
async function observed(pointer) {
  const titles = (await pointer.ask('Observed')).split('\t');
  return titles.filter((title) => ['a', 'b'].includes(title));
}
