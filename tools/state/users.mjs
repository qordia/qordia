// Runs a desk of several users, who sign in to it and keep their state in the storage service. For the
// tests of what the users of a desk share.
import { MemoryProvider } from '@qordia/storage-provider-kit';
import { loadDesks } from '@qordia/storage-server';

import { page } from '../runtime/devtools.mjs';
import { drive, forget, writeDesk } from '../runtime/launch.mjs';
import { SIGN_IN_PAGE, clickSignIn, serveSignIn } from '../sign-in/serve.mjs';
import { signIn } from '../sign-in/user.mjs';
import { serveState } from './service.mjs';

/**
 * Serves the desk `id`, which gets a storage service in memory, and signs its users in.
 * @param {object} of
 * @param {string} of.id
 * @param {(user: string) => string[]} of.groups The groups that the provider has a user in.
 * @param {(issuer: string) => { apps: { appId: string }[] }} of.manifest The desk's manifest, given the
 *   address of the provider.
 * @param {(() => unknown)[]} of.stops What to stop at the end, the last started first. It gets more.
 */
export async function serveUsers({ id, groups, manifest, stops }) {
  // The storage server reads the desks' roles from the folder that has a folder for each.
  const desks = `target/${id}`;
  const dir = `${desks}/${id}`;
  let user = '';
  const { close, env, issuer } = await serveSignIn((url) => signIn(url, user), { groups });
  stops.unshift(close);
  // The service reads only the roles, so the desk's manifest can get its address later.
  const local = manifest(issuer);
  writeDesk(dir, local);
  const provider = new MemoryProvider();
  const service = await serveState(provider, issuer, { desks: loadDesks(desks, issuer) });
  stops.unshift(() => {
    service.close();
  });
  const state = { remote: { url: service.url, scopes: ['state'] } };
  const desk = writeDesk(dir, Object.assign(local, { state }));
  /** @typedef {(port: number, pid: number) => Promise<void>} Test */
  /**
   * Runs `test` on the desk of the user who is signed in to it from the last run.
   * @param {Test} test
   */
  const again = (test) => drive(desk, `${dir}/runtime.log`, test, env);
  /**
   * Runs `test` on a computer that is new to `name`, who signs in there.
   * @param {string} name
   * @param {Test} test
   */
  const as = async (name, test) => {
    user = name;
    forget(id);
    await again(async (port, pid) => {
      await clickSignIn(await page(port, SIGN_IN_PAGE, 60_000));
      await test(port, pid);
    });
  };
  return { again, as, provider, service };
}
