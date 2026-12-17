/**
 * A Node.js program's place on a Qordia desk: standard FDC3 3.0 and the desk's state and user,
 * over the desk's local bridge.
 *
 * @packageDocumentation
 */
import { homedir } from 'node:os';

import { type ConnectOptions, type Desk, connectTo } from './desk';
import { bridgeFolder, running } from './discovery';

export type { ConnectOptions, Desk } from './desk';
export type { ConnectionState } from './link';
export { type ErrorCode, type PlatformError, QordiaError } from '@qordia/protocol';

/**
 * Finds the running desk and joins it as one of its apps of `type` `other`. Rejects with a
 * `QordiaError`: the desk's refusal, such as `unauthenticated` for a secret it does not know, or
 * `unavailable` when no desk with the app runs within `timeout`.
 */
export function connect(options: ConnectOptions = {}): Promise<Desk> {
  const place = {
    folder: bridgeFolder(process.platform, process.env, homedir()),
    env: process.env,
    running,
  };
  return connectTo(options, place, (url) => new WebSocket(url));
}
