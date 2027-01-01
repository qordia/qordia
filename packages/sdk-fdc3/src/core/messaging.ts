import { AbstractMessaging, type RegisterableListener } from '@finos/fdc3-agent-proxy';
import type { AppIdentifier } from '@finos/fdc3-standard';
import type { BrowserTypes } from '@finos/fdc3-schema';

type AppRequestMessage = BrowserTypes.AppRequestMessage;
/** A message from the desktop agent to the app. */
export type AgentMessage = BrowserTypes.AgentResponseMessage | BrowserTypes.AgentEventMessage;

/**
 * What the task queue uses of a message port, in a browser and in Node.js, where an idle port must
 * not keep the process alive. Node.js's types leave out its `onmessage`.
 */
interface Port {
  onmessage: (() => void) | null;
  ref?: () => void;
  unref?: () => void;
}

/**
 * Runs each task in a task of its own, in order. Hidden windows throttle timers but not
 * message ports, and fake timers in an app's tests leave message ports alone.
 */
function taskQueue(): (task: () => void) => void {
  const tasks: (() => void)[] = [];
  const { port1, port2 } = new MessageChannel();
  const receiver = port1 as unknown as Port;
  receiver.onmessage = () => {
    try {
      tasks.shift()?.();
    } finally {
      if (tasks.length === 0) {
        receiver.unref?.();
      }
    }
  };
  receiver.unref?.();
  return (task) => {
    tasks.push(task);
    receiver.ref?.();
    port2.postMessage(null);
  };
}

/** Sends one message, as JSON, to the desktop agent. */
export type Send = (json: string) => void | Promise<void>;

/**
 * The metadata of the context that `message` brings, if any. Apps get its time as a `Date`, which
 * the message, being JSON, gives as text.
 */
function contextMetadata(message: AgentMessage): { timestamp: Date } | null | undefined {
  switch (message.type) {
    case 'broadcastEvent':
    case 'intentEvent':
    case 'getCurrentContextResponse':
      return message.payload.metadata;
    case 'raiseIntentResultResponse':
      return message.payload.resultMetadata;
    default:
      return undefined;
  }
}

/**
 * The FDC3 proxy's connection to the desktop agent over one transport. Messages go out one
 * after another in the order the app made its calls, and each message from the agent goes to
 * every listener that wants it.
 */
export class QordiaMessaging extends AbstractMessaging {
  readonly #send: Send;
  readonly #listeners = new Map<string, RegisterableListener>();
  /** The ids of the listeners that `resubscribe` has not subscribed again yet. */
  readonly #returning = new Set<string>();
  readonly #later = taskQueue();
  #sending: Promise<void> = Promise.resolve();

  constructor(identity: AppIdentifier, send: Send) {
    super(identity);
    this.#send = send;
  }

  createUUID(): string {
    return crypto.randomUUID();
  }

  createMeta(): AppRequestMessage['meta'] {
    return {
      requestUuid: this.createUUID(),
      timestamp: new Date(),
      source: this.getAppIdentifier(),
    };
  }

  post(message: AppRequestMessage | BrowserTypes.WebConnectionProtocol6Goodbye): Promise<void> {
    // The goodbye belongs to the browser connection protocol; closing a window disconnects.
    if (message.type === 'WCP6Goodbye') {
      return Promise.resolve();
    }
    const json = JSON.stringify(message);
    // The proxy neither waits for nor catches `post`, so a failure is reported, not thrown. The
    // call that sent it then times out.
    this.#sending = this.#sending
      .then(() => this.#send(json))
      .catch((error: unknown) => {
        console.error('Qordia: the desktop agent did not take a message', error);
      });
    return this.#sending;
  }

  register(listener: RegisterableListener): void {
    if (listener.id !== null) {
      this.#listeners.set(listener.id, listener);
    }
  }

  unregister(id: string): void {
    this.#listeners.delete(id);
    this.#returning.delete(id);
  }

  /**
   * Subscribes every listener again, with the agent of a new connection, which has none of them.
   * A listener that the agent refuses, such as one on a private channel that ended, hears no more, nor
   * does one that the app unsubscribes meanwhile, by the id that it had.
   */
  async resubscribe(): Promise<void> {
    const listeners = [...this.#listeners];
    this.#listeners.clear();
    await Promise.all(
      listeners.map(async ([id, listener]) => {
        this.#returning.add(id);
        try {
          await listener.register();
          if (!this.#returning.has(id)) {
            await listener.unsubscribe();
          }
        } catch (error: unknown) {
          console.warn('Qordia: a listener ended with the connection it was made on', error);
        } finally {
          this.#returning.delete(id);
        }
      }),
    );
  }

  /** Delivers one message from the desktop agent, in a task of its own (see ADR 0003). */
  receive(message: AgentMessage): void {
    const metadata = contextMetadata(message);
    if (metadata) {
      metadata.timestamp = new Date(metadata.timestamp);
    }
    this.#later(() => {
      this.#dispatch(message);
    });
  }

  /** Resolves once every message received before now is delivered. */
  delivered(): Promise<void> {
    return new Promise((resolve) => {
      this.#later(resolve);
    });
  }

  #dispatch(message: AgentMessage): void {
    for (const listener of [...this.#listeners.values()]) {
      try {
        if (listener.filter(message)) {
          listener.action(message);
        }
      } catch (error: unknown) {
        // An app's handler threw; the other listeners still get the message.
        console.error('Qordia: a listener failed on a message from the desktop agent', error);
      }
    }
  }

  disconnect(): Promise<void> {
    this.#listeners.clear();
    return Promise.resolve();
  }
}
