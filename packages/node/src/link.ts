import { AsyncLocalStorage } from 'node:async_hooks';
import { setTimeout as sleep } from 'node:timers/promises';

import type { AppIdentifier } from '@finos/fdc3-standard';
import {
  type Ipc,
  type QordiaCallRequest,
  type QordiaCallResponse,
  QordiaError,
} from '@qordia/protocol';
import { EXCHANGE_TIMEOUT_MS } from '@qordia/sdk-fdc3';

import type { Found } from './discovery';
import { type Heard, type Joined, type Open, join } from './socket';

/** The state of a program's connection to the desk. */
export type ConnectionState = 'connected' | 'reconnecting' | 'closed';

/** The wait before the first try to join the desk again, in ms, which doubles up to the last. */
const FIRST_WAIT_MS = 500;
const LAST_WAIT_MS = 30_000;
/** How many FDC3 messages wait while the desk is away. */
const QUEUE_DEPTH = 1024;

/** How a link finds and joins the desk. */
export interface Linking {
  /** The desk to join, or undefined while none runs. */
  find(): Promise<Found | undefined>;
  open: Open;
  /** Whether to join the desk again after the connection drops. */
  reconnect: boolean;
  /** Why the program cannot join while no desk runs. */
  missing: string;
}

interface Call {
  resolve(result: unknown): void;
  reject(error: QordiaError): void;
}

/**
 * A program's lasting connection to the desk: it joins the desk again after a drop, and FDC3
 * messages wait for it meanwhile. Qordia's calls reject with `unavailable` while it is away.
 */
export class Link {
  /** The app instance that the desk made this program, which changes as it joins again. */
  identity: AppIdentifier;
  /** How much longer the program's requests may wait, for the user's approval. */
  readonly approvalWaitMs: number;
  /** Called with each FDC3 message from the desk. */
  onFdc3: (message: Heard) => void = () => undefined;
  /** Brings back what the program had on the desk, once it joined again. */
  restore: () => Promise<void> = () => Promise.resolve();
  /** Qordia's calls, over the bridge. */
  readonly ipc: Ipc = {
    invoke: (command, args) => this.#call(command, args),
    channel: (onMessage) => {
      this.#events = onMessage;
      return undefined;
    },
  };

  readonly #linking: Linking;
  readonly #stop = new AbortController();
  /** Set while the link brings back what the program had, whose messages go before those waiting. */
  readonly #restoring = new AsyncLocalStorage<true>();
  readonly #queue: { json: string; at: number }[] = [];
  readonly #calls = new Map<string, Call>();
  readonly #handlers = new Set<(state: ConnectionState) => void>();
  #state: ConnectionState | 'restoring' = 'connected';
  #joined: Joined | undefined;
  #events: ((message: unknown) => void) | undefined;

  private constructor(linking: Linking, joined: Joined) {
    this.#linking = linking;
    this.identity = joined.identity;
    this.approvalWaitMs = joined.approvalWaitMs;
    this.#take(joined);
  }

  /**
   * Joins the desk, trying again while none runs or it cannot be reached, for `timeout` ms. Rejects
   * with the desk's refusal at once, or with `unavailable` after `timeout`.
   */
  static async open(linking: Linking, timeout: number): Promise<Link> {
    const deadline = Date.now() + timeout;
    let last: QordiaError | undefined;
    for (let wait = FIRST_WAIT_MS; ; wait = longer(wait)) {
      try {
        const joined = await attempt(linking);
        if (joined !== undefined) {
          return new Link(linking, joined);
        }
      } catch (error) {
        last = QordiaError.from(error);
        if (last.code !== 'unavailable') {
          throw last;
        }
      }
      const left = deadline - Date.now();
      if (left <= 0) {
        throw last ?? new QordiaError({ code: 'unavailable', message: linking.missing });
      }
      await sleep(Math.min(wait, left));
    }
  }

  /** `work`, or why the connection closed for good, if that comes first. */
  orClosed<T>(work: Promise<T>): Promise<T> {
    const { signal } = this.#stop;
    return new Promise((resolve, reject) => {
      const closed = () => {
        reject(signal.reason as QordiaError);
      };
      if (signal.aborted) {
        closed();
      }
      signal.addEventListener('abort', closed, { once: true });
      work.then(resolve, reject).finally(() => {
        signal.removeEventListener('abort', closed);
      });
    });
  }

  /** Sends the FDC3 message `json`, or keeps it while the desk is away. */
  post(json: string): void {
    if (this.#state === 'connected' || this.#restoring.getStore() === true) {
      this.#joined?.send(json);
    } else {
      if (this.#queue.length >= QUEUE_DEPTH) {
        this.#queue.shift();
      }
      this.#queue.push({ json, at: Date.now() });
    }
  }

  /** Calls `handler` each time the state of the connection changes. */
  onChange(handler: (state: ConnectionState) => void): { unsubscribe(): void } {
    this.#handlers.add(handler);
    return {
      unsubscribe: () => {
        this.#handlers.delete(handler);
      },
    };
  }

  /** Leaves the desk for good. */
  close(): Promise<void> {
    this.#joined?.close();
    const message = 'the program closed its connection to the desk';
    this.#end(new QordiaError({ code: 'unavailable', message }));
    return Promise.resolve();
  }

  #take(joined: Joined): void {
    this.#joined = joined;
    joined.onMessage = (message) => {
      this.#hear(message);
    };
    joined.onClose = (error) => {
      this.#dropped(error);
    };
  }

  #hear(message: Heard): void {
    if (message.type === 'qordiaCallResponse') {
      const { meta, payload } = message as unknown as QordiaCallResponse;
      const call = this.#calls.get(meta.requestUuid);
      this.#calls.delete(meta.requestUuid);
      if (payload.error === undefined) {
        call?.resolve(payload.result ?? null);
      } else {
        call?.reject(new QordiaError(payload.error));
      }
    } else if (message.type === 'qordiaEvent') {
      this.#events?.(message['payload']);
    } else if (message.type !== 'WSCPGoodbye') {
      this.onFdc3(message);
    }
  }

  #call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    const joined = this.#joined;
    if (joined === undefined || this.#state === 'reconnecting') {
      const message = 'the program is not connected to the desk now';
      return Promise.reject(new QordiaError({ code: 'unavailable', message }));
    }
    const request: QordiaCallRequest = {
      type: 'qordiaCallRequest',
      meta: { requestUuid: crypto.randomUUID(), timestamp: new Date().toISOString() },
      payload: { command, args },
    };
    return new Promise<T>((resolve, reject) => {
      this.#calls.set(request.meta.requestUuid, { resolve, reject });
      joined.send(JSON.stringify(request));
    });
  }

  /**
   * The connection dropped because of `error`: the program joins the desk again, if it may. It does
   * not once the user refused it, as that would have them asked again.
   */
  #dropped(error: QordiaError): void {
    this.#joined = undefined;
    this.#refuseCalls(error.message);
    if (!this.#linking.reconnect || error.code === 'permission_denied') {
      this.#end(error);
    } else {
      this.#set('reconnecting');
      void this.#rejoin();
    }
  }

  async #rejoin(): Promise<void> {
    for (let wait = FIRST_WAIT_MS; ; wait = longer(wait)) {
      try {
        await sleep(wait, undefined, { signal: this.#stop.signal });
        const joined = await attempt(this.#linking);
        if (joined !== undefined) {
          await this.#rejoined(joined);
          return;
        }
      } catch (error) {
        if (this.#stop.signal.aborted) {
          return;
        }
        console.debug('Qordia: the program could not join the desk again yet', error);
      }
    }
  }

  /** Takes `joined`, brings back what the program had, then sends what waited. */
  async #rejoined(joined: Joined): Promise<void> {
    if (this.#stop.signal.aborted) {
      joined.close();
      return;
    }
    this.identity = joined.identity;
    this.#state = 'restoring';
    this.#take(joined);
    await this.#restoring.run(true, async () => {
      // Events first, so that what the program follows misses no change while it reads it again.
      if (this.#events !== undefined) {
        await this.#call('watch_events').catch(warn);
      }
      await this.restore().catch(warn);
    });
    if (this.#joined === joined) {
      // Those that the program still waits for an answer to.
      const since = Date.now() - EXCHANGE_TIMEOUT_MS - this.approvalWaitMs;
      for (const { json, at } of this.#queue.splice(0)) {
        if (at > since) {
          joined.send(json);
        }
      }
      this.#set('connected');
    }
  }

  #end(why: QordiaError): void {
    this.#joined = undefined;
    this.#stop.abort(why);
    this.#queue.length = 0;
    this.#refuseCalls(why.message);
    this.#set('closed');
  }

  #refuseCalls(message: string): void {
    for (const call of this.#calls.values()) {
      call.reject(new QordiaError({ code: 'unavailable', message }));
    }
    this.#calls.clear();
  }

  #set(state: ConnectionState): void {
    if (this.#state === state) {
      return;
    }
    this.#state = state;
    for (const handler of [...this.#handlers]) {
      try {
        handler(state);
      } catch (error) {
        console.error('Qordia: a connection handler failed', error);
      }
    }
  }
}

function warn(error: unknown): void {
  console.warn('Qordia: not all that the program had on the desk came back', error);
}

/** Joins the desk that `linking` finds, or gives undefined while none runs. */
async function attempt(linking: Linking): Promise<Joined | undefined> {
  const found = await linking.find();
  return found === undefined ? undefined : join(found, linking.open);
}

/** The wait before the try after one that came after `wait`, in ms. */
function longer(wait: number): number {
  return Math.min(wait * 2, LAST_WAIT_MS);
}
