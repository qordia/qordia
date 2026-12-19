// `node tools/release/channels.mjs <site>`: writes the channels' files into `<site>/releases/`, which
// qordia.app serves, from the releases published on GitHub (docs/adr/0021-releases-and-updates.md):
// `stable.json` names the newest release, and `beta.json` the newer of it and the newest
// pre-release. It writes no file of a channel with no release. `GH_TOKEN`, if set, lifts GitHub's
// limit on requests.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { releaseParts } from './build.mjs';

const [site, ...rest] = process.argv.slice(2);
if (site === undefined || rest.length > 0) {
  console.error('Usage: node tools/release/channels.mjs <site>');
  process.exit(2);
}

const repository = process.env['GITHUB_REPOSITORY'] ?? 'qordia/qordia';
const token = process.env['GH_TOKEN'];
const response = await fetch(`https://api.github.com/repos/${repository}/releases?per_page=100`, {
  headers: {
    accept: 'application/vnd.github+json',
    ...(token === undefined || token === '' ? {} : { authorization: `Bearer ${token}` }),
  },
});
if (!response.ok) throw new Error(`GitHub's releases: ${String(response.status)}`);
/** @type {unknown} */
const listed = await response.json();
const versions = /** @type {{ tag_name: string, draft: boolean }[]} */ (listed)
  .filter((release) => !release.draft && release.tag_name.startsWith('v'))
  .map((release) => release.tag_name.slice(1))
  .filter((version) => {
    try {
      releaseParts(version);
      return true;
    } catch {
      return false;
    }
  })
  .sort((a, b) => newer(b, a));
const folder = join(resolve(site), 'releases');
mkdirSync(folder, { recursive: true });
const channels = { stable: versions.find((version) => !version.includes('-')), beta: versions[0] };
for (const [channel, version] of Object.entries(channels)) {
  if (version === undefined) continue;
  writeFileSync(join(folder, `${channel}.json`), `${JSON.stringify({ channel, version })}\n`);
  console.log(`${channel}: ${version}`);
}

/**
 * Above 0 if the release `a` is newer than `b`, below if older.
 * @param {string} a
 * @param {string} b
 */
function newer(a, b) {
  const [x, y] = [releaseParts(a), releaseParts(b)];
  const at = x.findIndex((part, index) => part !== y[index]);
  return at < 0 ? 0 : (x[at] ?? 0) - (y[at] ?? 0);
}
