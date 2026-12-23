import type { AppIdentifier } from '@finos/fdc3-standard';
import {
  type ErrorCode,
  QordiaError,
  type WscpApplicationConnect,
  type WscpConnectFailed,
  type WscpDesktopAgentConnect,
  type WscpGoodbye,
} from '@qordia/protocol';

import type { Found } from './discovery';

/** How long the desk may take to welcome a program, in ms. */
const WELCOME_WAIT_MS = 10_000;

/** The code that the desk closes a connection with, for each error: 4000 plus its HTTP status. */
const CLOSE_CODES: Partial<Record<number, ErrorCode>> = {
  4400: 'invalid_input',
  4401: 'unauthenticated',
  4403: 'permission_denied',
  4404: 'not_found',
  4408: 'timeout',
  4409: 'conflict',
  4429: 'limit_exceeded',
  4500: 'internal',
  4503: 'unavailable',
};

/** Opens a WebSocket to `url`: Node.js's own, which sends no `Origin`. */
export type Open = (url: string) => WebSocket;

/** A message from the desk, once it welcomed the program. */
export type Heard = { type: string } & Record<string, unknown>;

/** A program's connection to a desk's bridge, which the desk welcomed. */
export interface Joined {
  /** The app instance that the desk made this program. */
  readonly identity: AppIdentifier;
  /** How much longer its requests may wait, for the user's approval: 0, unless it is an agent. */
  readonly approvalWaitMs: number;
  /** Sends `json` to the desk, unless the connection has closed. */
  send(json: string): void;
  /** Says goodbye and closes the connection. */
  close(): void;
  /** Called with each message from the desk. */
  onMessage: (message: Heard) => void;
  /** Called once when the connection closes, other than by `close`, with why. */
  onClose: (error: QordiaError) => void;
}

/** The error that the desk's close of a connection with `code` and `reason` means. */
function closeError(code: number, reason: string): QordiaError {
  const message = reason === '' ? 'the connection to the desk closed' : reason;
  return new QordiaError({ code: CLOSE_CODES[code] ?? 'unavailable', message });
}

/**
 * Joins the desk whose bridge `found` names, over a socket from `open`. Rejects with the
 * `QordiaError` of the desk's refusal, `unavailable` when the desk cannot be reached, or `timeout`.
 */
export function join(found: Found, open: Open): Promise<Joined> {
  const socket = open(found.url);
  return new Promise((resolve, reject) => {
    let refusal: string | undefined;
    const waited = setTimeout(() => {
      reject(new QordiaError({ code: 'timeout', message: 'the desk did not welcome the program' }));
      socket.close();
    }, WELCOME_WAIT_MS);
    socket.onopen = () => {
      socket.send(JSON.stringify(hello(found.secret)));
    };
    socket.onmessage = (event: MessageEvent) => {
      const message = parse(event.data);
      if (message?.type === 'WSCPDesktopAgentConnect') {
        clearTimeout(waited);
        const { payload } = message as unknown as WscpDesktopAgentConnect;
        resolve(joined(socket, payload.implementationMetadata['appMetadata'] as Welcomed));
      } else if (message?.type === 'WSCPConnectFailed') {
        refusal = (message as unknown as WscpConnectFailed).payload.message;
      }
    };
    socket.onclose = (event) => {
      clearTimeout(waited);
      reject(closeError(event.code, refusal ?? event.reason));
    };
    // Node.js 22.13 reports a connection that fails with an error but no close.
    socket.onerror = () => {
      clearTimeout(waited);
      reject(new QordiaError({ code: 'unavailable', message: 'the desk cannot be reached' }));
    };
  });
}

/** The program's hello, with `secret`. */
function hello(secret: string): WscpApplicationConnect {
  return {
    type: 'WSCPApplicationConnect',
    meta: { timestamp: new Date().toISOString(), connectionAttemptUuid: crypto.randomUUID() },
    payload: { protocolVersion: '1.0', sharedSecret: secret },
  };
}

/** The program's own app, as the desk's welcome describes it. */
interface Welcomed extends Required<AppIdentifier> {
  instanceMetadata?: { approvalWaitMs?: number };
}

/** The connection over `socket`, once the desk welcomed the program as `app`. */
function joined(socket: WebSocket, app: Welcomed): Joined {
  const connection: Joined = {
    identity: { appId: app.appId, instanceId: app.instanceId },
    approvalWaitMs: app.instanceMetadata?.approvalWaitMs ?? 0,
    send: (json) => {
      if (socket.readyState === WebSocket.OPEN) {
        socket.send(json);
      }
    },
    close: () => {
      socket.onclose = null;
      const goodbye: WscpGoodbye = {
        type: 'WSCPGoodbye',
        meta: { timestamp: new Date().toISOString() },
      };
      connection.send(JSON.stringify(goodbye));
      socket.close(1000);
    },
    onMessage: () => undefined,
    onClose: () => undefined,
  };
  socket.onmessage = (event: MessageEvent) => {
    const message = parse(event.data);
    if (message !== undefined) {
      connection.onMessage(message);
    }
  };
  socket.onerror = null;
  socket.onclose = (event) => {
    connection.onClose(closeError(event.code, event.reason));
  };
  return connection;
}

/** The message in `data`, if it is JSON with a `type`. */
function parse(data: unknown): Heard | undefined {
  try {
    const message = JSON.parse(String(data)) as unknown;
    const typed = typeof message === 'object' && message !== null && 'type' in message;
    return typed ? (message as Heard) : undefined;
  } catch {
    return undefined;
  }
}
