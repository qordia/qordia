/**
 * Types generated from schemas/ plus the single IPC client. The only package that talks to
 * Tauri.
 *
 * @packageDocumentation
 */
export type * from './generated/index';
export { unlessAborted } from './abort';
export { fromBase64, toBase64 } from './base64';
export {
  type Connection,
  type DeskEvent,
  type Ipc,
  connection,
  connectionOf,
  createConnection,
  installConnection,
} from './connection';
export { QordiaError } from './error';
export { wholePosition, wholeSize } from './pixels';
export { type InTurn, inTurn } from './turns';
