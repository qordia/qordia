// `node tools/release/channels.mjs <site>`: writes the channels' files into `<site>/releases/`, which
// qordia.app serves, from the releases published on GitHub, `withdrawn.json` and `held.json`, as
// `offers.mjs` says. It writes no file of a channel with no release. `GH_TOKEN`, if set, lifts
// GitHub's limit on requests.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { releaseParts } from './build.mjs';
import { offers } from './offers.mjs';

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
const releases = /** @type {{ tag_name: string, draft: boolean, published_at: string }[]} */ (
  listed
)
  .filter((release) => !release.draft && release.tag_name.startsWith('v'))
  .map((release) => ({
    version: release.tag_name.slice(1),
    published: Date.parse(release.published_at),
  }))
  .filter(({ version }) => {
    try {
      releaseParts(version);
      return true;
    } catch {
      return false;
    }
  });
const list = (/** @type {string} */ name) => {
  /** @type {unknown} */
  const versions = JSON.parse(readFileSync(join('tools/release', name), 'utf8'));
  return /** @type {string[]} */ (versions);
};
const lists = { withdrawn: list('withdrawn.json'), held: list('held.json'), now: Date.now() };
const folder = join(resolve(site), 'releases');
mkdirSync(folder, { recursive: true });
for (const [name, offer] of offers(releases, lists)) {
  writeFileSync(join(folder, `${name}.json`), `${JSON.stringify(offer)}\n`);
  console.log(`${name}: ${offer.version}`);
}
