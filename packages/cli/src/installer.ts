/**
 * `qordia package --installer`: the desk with the runtime it names, as an installer for the system
 * it is made on: a setup program on Windows, a disk image on macOS. Nothing is compiled.
 */
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { macInstaller } from './installer/mac';
import { signer, type Staged } from './installer/stage';
import { windowsInstaller } from './installer/windows';
import { checked } from './package';
import type { Runtime } from './runtime/resolve';

const MAKERS: Partial<Record<NodeJS.Platform, (staged: Staged) => string | Promise<string>>> = {
  win32: windowsInstaller,
  darwin: macInstaller,
};

/**
 * Writes the installer of the desk of the manifest `manifest`, with the runtime `find` gives once
 * the desk is checked, into `dist` beside it, each program signed by the command `sign`, if any.
 * Returns what to tell the user.
 */
export async function packageInstaller(
  manifest: string,
  find: () => Promise<Runtime>,
  sign?: string,
): Promise<string[]> {
  const make = MAKERS[process.platform];
  if (make === undefined) {
    throw new Error('installers are made on Windows and on macOS, for the system they are made on');
  }
  const bytes = readFileSync(manifest);
  const desk = await checked(manifest, bytes);
  const extension = desk.local.find(({ path }) => path.startsWith('extensions'));
  if (extension !== undefined) {
    throw new Error(
      `${extension.path} of ${manifest}: an installer does not hold extensions yet, so leave ` +
        '`extensions` out of the desk it installs',
    );
  }
  const dist = join(dirname(manifest), 'dist');
  const runtime = await find();
  const staged = { manifest, bytes, desk, runtime, dist, sign: signer(sign) };
  const installer = await make(staged);
  const notes = [
    `Wrote ${installer}: it installs ${desk.name}, with the runtime ${runtime.version}.`,
  ];
  if (sign === undefined) {
    notes.push(
      'It is not signed, so Windows SmartScreen and macOS Gatekeeper warn its users: give --sign ' +
        'with the command that signs a file, such as --sign "signtool sign /a {file}".',
    );
  }
  return notes;
}
