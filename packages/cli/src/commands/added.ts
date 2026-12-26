/** What the commands of `qordia add` share. */
import { dirname } from 'node:path';

import type { Added } from '../adding';
import { npmShown } from '../npm';

export const MANIFEST = ['--manifest <qordia.json>', "the desk's manifest", 'qordia.json'] as const;
export const NO_INSTALL = ['--no-install', "do not install the desk's packages with npm"] as const;

/**
 * Says what was added, `what`, to the desk of `manifest`, installs its packages if `installs`, and
 * says what is left.
 */
export async function reportAdded(
  what: string,
  { folder, notes }: Added,
  manifest: string,
  installs: boolean,
): Promise<void> {
  console.log(`Added ${what} in ${folder}.`);
  if (installs) await npmShown(['install'], dirname(manifest));
  for (const note of notes) console.log(note);
}
