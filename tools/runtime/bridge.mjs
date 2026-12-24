// The bridge file of a desk, which its programs find it by. See docs/bridge.md.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { poll } from './devtools.mjs';
import { KEPT } from './launch.mjs';

/** @typedef {import('@qordia/protocol').BridgeFile} BridgeFile */

/**
 * Where the desk `desk` writes its bridge file.
 * @param {string} desk
 */
export function bridgeFile(desk) {
  return join(KEPT, 'bridge', `${desk}.json`);
}

/**
 * The bridge file of the desk `desk` on the runtime `pid`, once it has written it. A file that a desk
 * left as it was stopped stays until this desk replaces it.
 * @param {string} desk
 * @param {number} pid
 */
export function bridgeOf(desk, pid) {
  const file = bridgeFile(desk);
  const written = () => {
    const text = existsSync(file) ? readFileSync(file, 'utf8') : '{}';
    /** @type {unknown} */
    const parsed = JSON.parse(text);
    const bridge = /** @type {Partial<BridgeFile>} */ (parsed);
    return Promise.resolve(bridge.pid === pid ? /** @type {BridgeFile} */ (bridge) : undefined);
  };
  return poll(written, 60_000, 'the desk wrote no bridge file of its own');
}
