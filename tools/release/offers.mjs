// What each channel's files offer (docs/adr/0021-releases-and-updates.md): `<channel>.json`, for
// the pilot ring, the newest release on the channel, and `<channel>-broad.json`, for the broad
// ring, the newest that has been out for a week. Neither offers a version `withdrawn.json` lists,
// and broad offers none `held.json` lists either.
import { releaseParts } from './build.mjs';

/** How long a release is out before the broad ring takes it. */
export const BROAD_AFTER = 7 * 24 * 60 * 60 * 1000;

/** Each channel, and whether a version counts on it. */
const CHANNELS = /** @type {const} */ ([
  ['stable', (/** @type {string} */ version) => !version.includes('-')],
  ['beta', () => true],
]);

/**
 * The version each channel's file offers, by the file's name without `.json`.
 * @param {{ version: string, published: number }[]} releases each, with when it was published.
 * @param {{ withdrawn: string[], held: string[], now: number }} lists
 * @returns {Map<string, { channel: string, version: string }>}
 */
export function offers(releases, { withdrawn, held, now }) {
  const sorted = [...releases].sort((a, b) => newer(b.version, a.version));
  /** @type {Map<string, { channel: string, version: string }>} */
  const files = new Map();
  for (const [channel, counts] of CHANNELS) {
    const kept = sorted.filter(({ version }) => counts(version) && !withdrawn.includes(version));
    const [pilot] = kept;
    const broad = kept.find(
      ({ version, published }) => now - published >= BROAD_AFTER && !held.includes(version),
    );
    if (pilot !== undefined) files.set(channel, { channel, version: pilot.version });
    if (broad !== undefined) files.set(`${channel}-broad`, { channel, version: broad.version });
  }
  return files;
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
