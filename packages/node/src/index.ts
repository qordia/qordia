/**
 * A Node.js program's place on a Qordia desk: standard FDC3 3.0 and the desk's state and user,
 * over the desk's local bridge.
 *
 * @packageDocumentation
 */
import { homedir } from 'node:os';

import {
  type AgentDesk,
  type AgentOptions,
  type ConnectOptions,
  type Desk,
  connectAgentTo,
  connectTo,
} from './desk';
import { type Place, bridgeFolder, running } from './discovery';

export type { AgentDesk, AgentOptions, ConnectOptions, Desk } from './desk';
export type { ConnectionState } from './link';
export { type ErrorCode, type PlatformError, QordiaError } from '@qordia/protocol';

/**
 * Finds the running desk and joins it as one of its apps of `type` `other`, or as what the runtime
 * started this program as, such as a native app of `native.fdc3`. Rejects with a
 * `QordiaError`: the desk's refusal, such as `unauthenticated` for a secret it does not know, or
 * `unavailable` when no desk with the app runs within `timeout`.
 */
export function connect(options: ConnectOptions = {}): Promise<Desk> {
  return connectTo(options, here(), openSocket);
}

/**
 * As `connect`, for a program that is one of the desk's agents and acts when its own user or model
 * says so, such as an MCP server. The desk asks its user to let an agent's program in, and this one
 * asks for nothing until it first uses a tool or FDC3, so nobody is asked before that. Rejects with
 * `permission_denied` for an app that is no agent. It does not join again by itself: an agent whose
 * connection closed joins as it is next used.
 */
export function connectAgent(options: AgentOptions): Promise<AgentDesk> {
  return connectAgentTo(options, here(), openSocket);
}

const openSocket = (url: string) => new WebSocket(url);

/** Where a program on this computer finds the user's desks. */
function here(): Place {
  return {
    folder: bridgeFolder(process.platform, process.env, homedir()),
    env: process.env,
    running,
  };
}
