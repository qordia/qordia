/** `qordia add copilot`: Qordia's own copilot, a page in an npm package, as an agent of the desk. */
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import type { Added } from './adding';
import { type Provider, withAgent } from './model-endpoint';
import type { npmShown } from './npm';
import { ownVersion } from './own';

const PACKAGE = '@qordia/copilot';
const FOLDER = `node_modules/${PACKAGE}`;

/**
 * Lists the copilot in the `apps` of the desk of `manifest`, with what the other apps share and mark
 * for agents, and with the endpoint of `provider`, unless the desk has it, in `agents.endpoints`. Has
 * `npm` install its package first, or says how to if there is none.
 */
export async function addCopilot(
  provider: Provider,
  manifest: string,
  npm: typeof npmShown | undefined,
): Promise<Added> {
  const page = {
    type: 'web',
    details: { url: `${FOLDER}/dist/index.html` },
    window: { width: 420, height: 620 },
  };
  const start = "Open it from the desk's launcher.";
  const { text, notes } = await withAgent(manifest, 'copilot', provider, page, start);
  // Into the desk's own folder, which npm would pass over for a parent that has a package.json.
  const install = ['install', '--prefix', '.', `${PACKAGE}@${ownVersion()}`];
  await npm?.(install, dirname(manifest));
  writeFileSync(manifest, text);
  const first = npm === undefined ? [`Install its package: npm ${install.join(' ')}`] : [];
  return { folder: join(dirname(manifest), FOLDER), notes: [...first, ...notes] };
}
