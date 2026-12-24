import type { DesktopAgent, Listener } from '@finos/fdc3-standard';
import {
  type CancelledNotificationParams,
  type RequestId,
  SUBSCRIPTION_ID_META_KEY,
  type SubscriptionsAcknowledgedNotificationParams,
  type Transport,
  isJSONRPCNotification,
} from '@modelcontextprotocol/server';

/** The resource of a channel is this and the channel's id, percent-encoded. */
const CHANNELS = 'desk://channels/';
/**
 * The least time between two updates, in ms, on average over the channels that a client follows: it
 * may read a channel after each, which counts towards the agent's calls for the minute.
 */
const TELL_MS = 5_000;

/** The resource that `channel` is. */
export function uriOf(channel: string): string {
  return CHANNELS + encodeURIComponent(channel);
}

/** The channel that the resource `uri` is, if it is one. */
export function channelOf(uri: string): string | undefined {
  try {
    return uri.startsWith(CHANNELS) ? decodeURIComponent(uri.slice(CHANNELS.length)) : undefined;
  } catch {
    return undefined;
  }
}

/** What a client follows: the channels that it subscribed to, by what names the subscription. */
export class Follows {
  readonly #channels = new Map<RequestId, string[]>();
  readonly #listeners = new Map<string, Listener[]>();
  readonly #changed: (channel: string) => void;
  /** When each channel was last told of. */
  readonly #told = new Map<string, number>();
  /** The channels that are about to be told of. */
  readonly #due = new Set<string>();
  #fdc3: DesktopAgent | undefined;
  #listening: Promise<void> = Promise.resolve();

  /** Calls `changed` with each channel that is followed as its context changes. */
  constructor(changed: (channel: string) => void) {
    this.#changed = changed;
  }

  /** The client follows `channels`, until `end` with the same `id`. */
  begin(id: RequestId, channels: string[]): void {
    this.#channels.set(id, channels);
    this.#listen();
  }

  end(id: RequestId): void {
    if (this.#channels.delete(id)) {
      this.#listen();
    }
  }

  /** Listens over `fdc3` from now on, or to nothing while there is none. */
  use(fdc3: DesktopAgent | undefined): void {
    this.#fdc3 = fdc3;
    this.#listeners.clear();
    this.#listen();
  }

  #listen(): void {
    this.#listening = this.#listening.then(() => this.#update());
  }

  /**
   * Listens on the channels that are followed, and on no others. It asks the desk for one thing at a
   * time, as the desk asks its user about one of an agent at a time.
   */
  async #update(): Promise<void> {
    const fdc3 = this.#fdc3;
    if (fdc3 === undefined) {
      return;
    }
    const followed = new Set([...this.#channels.values()].flat());
    for (const [channel, listeners] of [...this.#listeners]) {
      if (!followed.has(channel)) {
        this.#listeners.delete(channel);
        await unsubscribe(listeners);
      }
    }
    for (const channel of followed) {
      if (this.#fdc3 === fdc3 && !this.#listeners.has(channel)) {
        await this.#hear(fdc3, channel);
      }
    }
  }

  /** Listens on the channel `id`, or leaves it for the next time that the client follows something. */
  async #hear(fdc3: DesktopAgent, id: string): Promise<void> {
    const changed = () => {
      this.#tell(id);
    };
    const listeners: Listener[] = [];
    try {
      const channel = await fdc3.getOrCreateChannel(id);
      listeners.push(await channel.addContextListener(null, changed));
      listeners.push(await channel.addEventListener('contextCleared', changed));
    } catch (error) {
      report(error);
      await unsubscribe(listeners);
      return;
    }
    if (this.#fdc3 === fdc3) {
      this.#listeners.set(id, listeners);
      // It may have changed since the client last read it.
      changed();
    }
  }

  /** Tells of `channel` now, or a while after the last time. */
  #tell(channel: string): void {
    if (this.#due.has(channel)) {
      return;
    }
    this.#due.add(channel);
    const since = Date.now() - (this.#told.get(channel) ?? 0);
    const tell = () => {
      this.#due.delete(channel);
      this.#told.set(channel, Date.now());
      this.#changed(channel);
    };
    setTimeout(tell, Math.max(0, TELL_MS * this.#listeners.size - since)).unref();
  }
}

async function unsubscribe(listeners: Listener[]): Promise<void> {
  for (const listener of listeners) {
    await listener.unsubscribe().catch(report);
  }
}

function report(error: unknown): void {
  console.error('Qordia: the server could not follow a channel of the desk', error);
}

/**
 * `wire`, on which `follows` hears what a client of MCP 2026-07-28 subscribes to. The SDK answers
 * `subscriptions/listen` itself, and tells the server nothing of it.
 */
export function heard(wire: Transport, follows: Follows): Transport {
  const outer: Transport = {
    start: () => {
      wire.onclose = () => outer.onclose?.();
      wire.onerror = (error) => outer.onerror?.(error);
      wire.onmessage = (message, extra) => {
        if (isJSONRPCNotification(message) && message.method === 'notifications/cancelled') {
          const { requestId } = (message.params ?? {}) as CancelledNotificationParams;
          if (requestId !== undefined) follows.end(requestId);
        }
        outer.onmessage?.(message, extra);
      };
      return wire.start();
    },
    send: (message, options) => {
      if (
        isJSONRPCNotification(message) &&
        message.method === 'notifications/subscriptions/acknowledged'
      ) {
        const { _meta, notifications } =
          message.params as unknown as SubscriptionsAcknowledgedNotificationParams;
        const channels = (notifications.resourceSubscriptions ?? []).flatMap(
          (uri) => channelOf(uri) ?? [],
        );
        follows.begin(_meta?.[SUBSCRIPTION_ID_META_KEY] as RequestId, channels);
      }
      return wire.send(message, options);
    },
    close: () => wire.close(),
  };
  return outer;
}
