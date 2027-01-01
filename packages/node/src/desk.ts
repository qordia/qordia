import type { AppIdentifier, DesktopAgent } from '@finos/fdc3-standard';
import {
  type Auth,
  type Gateway,
  type State,
  type ThisAgent,
  createPlatform,
} from '@qordia/platform';
import { QordiaError, createConnection } from '@qordia/protocol';
import {
  type AgentMessage,
  EXCHANGE_TIMEOUT_MS,
  QordiaMessaging,
  askUser,
  createDesktopAgent,
} from '@qordia/sdk-fdc3';

import { type Place, find as findDesk, startedAs } from './discovery';
import { type ConnectionState, Link } from './link';
import { lasting, settle } from './restore';
import type { Heard, Open } from './socket';

export interface ConnectOptions {
  /**
   * One of the desk's apps of `type` `other`, which this program is. Leave it out in a program
   * that the runtime started, a native app or an extension, which joins as itself.
   */
  appId?: string;
  /** The id of the desk to join, when more than one running desk has the app. */
  desk?: string;
  /** How long `connect` looks for the desk, in ms: 30 000 by default. */
  timeout?: number;
  /** Whether to join the desk again after the connection drops: true by default. */
  reconnect?: boolean;
}

/** How an agent joins the desk: as `connect` does, once. */
export interface AgentOptions extends Omit<ConnectOptions, 'reconnect'> {
  appId: string;
}

/** A program's place on the desk. */
export interface Desk {
  /** Standard FDC3 3.0, as `window.fdc3` is in the desk's windows. */
  readonly fdc3: DesktopAgent;
  /** What apps keep on the desk, as in `@qordia/platform`. */
  readonly state: State;
  /** The user who signed in to the desk, as in `@qordia/platform`. */
  readonly auth: Pick<Auth, 'getToken' | 'getUser' | 'onSignOut' | 'onSessionChange'>;
  /** What the program may do as one of the desk's agents, as in `@qordia/platform`. */
  readonly agent: ThisAgent;
  /** The way of the desk's agents to models and MCP servers, as in `@qordia/platform`. */
  readonly gateway: Gateway;
  /** Calls `handler` each time the connection to the desk drops, comes back or closes. */
  onConnectionChange(handler: (state: ConnectionState) => void): { unsubscribe(): void };
  /** Leaves the desk. */
  close(): Promise<void>;
}

/** An agent's place on the desk, which ends with its connection. */
export interface AgentDesk extends Pick<
  Desk,
  'agent' | 'gateway' | 'onConnectionChange' | 'close'
> {
  /**
   * Standard FDC3 3.0, as in `Desk`, which starts the first time that the program asks for it. The
   * desk asks its user to let the agent in for that, as for its first call of a tool or its first
   * request through the gateway.
   */
  fdc3(): Promise<DesktopAgent>;
}

/** The FDC3 proxy's messaging over `link`, as the app instance that the desk made it each time. */
class BridgeMessaging extends QordiaMessaging {
  readonly #link: Link;

  constructor(link: Link) {
    super(link.identity, (json) => {
      link.post(json);
    });
    this.#link = link;
  }

  override getAppIdentifier(): AppIdentifier {
    return this.#link.identity;
  }

  /** Whatever waits for the desk hears at once that the connection closed for good. */
  override waitFor: QordiaMessaging['waitFor'] = (...wanted) =>
    this.#link.orClosed(super.waitFor(...wanted));
}

/** `connect`, looking for the desk in `place` and opening its sockets with `open`. */
export async function connectTo(options: ConnectOptions, place: Place, open: Open): Promise<Desk> {
  const link = await openLink(options, place, open, options.reconnect ?? true);
  try {
    const agent = await desktopAgent(link);
    const platform = createPlatform(createConnection(link.ipc));
    const state = lasting(platform.state);
    link.restore = () => settle([agent.restore(), state.reread()]);
    return {
      fdc3: agent.fdc3,
      state: state.state,
      auth: platform.auth,
      agent: platform.agent,
      gateway: platform.gateway,
      onConnectionChange: (handler) => link.onChange(handler),
      close: () => link.close(),
    };
  } catch (error) {
    await link.close();
    throw error;
  }
}

/** `connectAgent`, looking for the desk in `place` and opening its socket with `open`. */
export async function connectAgentTo(
  options: AgentOptions,
  place: Place,
  open: Open,
): Promise<AgentDesk> {
  const link = await openLink(options, place, (url) => open(`${url}/agent`), false);
  const { agent, gateway } = createPlatform(createConnection(link.ipc));
  let started: Promise<DesktopAgent> | undefined;
  return {
    agent,
    gateway,
    fdc3: () => (started ??= desktopAgent(link).then(({ fdc3 }) => fdc3)),
    onConnectionChange: (handler) => link.onChange(handler),
    close: () => link.close(),
  };
}

/** Joins the desk in `place` over a socket from `open`, and again after a drop with `reconnect`. */
function openLink(
  { appId: named, desk, timeout = 30_000 }: ConnectOptions,
  place: Place,
  open: Open,
  reconnect: boolean,
): Promise<Link> {
  const appId = named ?? startedAs(place.env);
  const find = () => findDesk({ appId, desk }, place);
  const missing = `no running desk has the app ${String(appId)}`;
  // An extension joins without an app, and ends with its connection, as the runtime starts it again.
  const again = reconnect && appId !== undefined;
  return Link.open({ find, open, reconnect: again, missing }, timeout);
}

/**
 * The FDC3 desktop agent over `link`, connected, and what brings back what it had once the program
 * joined the desk again: its user channel, its app channels and then its listeners, which listen
 * again even if a channel cannot come back.
 */
async function desktopAgent(link: Link): Promise<{ fdc3: DesktopAgent; restore(): Promise<void> }> {
  const messaging = new BridgeMessaging(link);
  // No more than the desk's own cap on app channels, as each came from the desk.
  const appChannels = new Set<string>();
  link.onFdc3 = (message) => {
    noteAppChannel(message, appChannels);
    messaging.receive(message as unknown as AgentMessage);
  };
  const fdc3 = createDesktopAgent(messaging, askUser(link.ipc), link.approvalWaitMs);
  let { instanceId } = link.identity;
  const restore = async () => {
    const same = link.identity.instanceId === instanceId;
    ({ instanceId } = link.identity);
    let told: string | null | undefined;
    const follow = async () => {
      told = await followDesk(fdc3, messaging, told);
    };
    const channels = settle([
      same ? follow() : rejoin(fdc3, messaging),
      ...[...appChannels].map((id) => fdc3.getOrCreateChannel(id)),
    ]);
    await channels.catch(() => undefined);
    await messaging.resubscribe();
    // The user may have put it on another channel before its listeners were back.
    await settle([channels, same ? follow() : Promise.resolve()]);
  };
  try {
    await fdc3.connect();
  } catch (error) {
    if (error instanceof QordiaError) {
      throw error;
    }
    const why = error instanceof Error ? error.message : String(error);
    throw new QordiaError({ code: 'internal', message: `FDC3 could not start: ${why}` });
  }
  return { fdc3, restore };
}

/**
 * Joins the program's user channel, if it was on one, on the desk alone: the agent's `joinUserChannel`
 * would also give its listeners the channel's context, which they get again as they listen again.
 */
async function rejoin(fdc3: DesktopAgent, messaging: QordiaMessaging): Promise<void> {
  const channel = await fdc3.getCurrentChannel();
  if (channel === null) {
    return;
  }
  const request = {
    type: 'joinUserChannelRequest' as const,
    meta: messaging.createMeta(),
    payload: { channelId: channel.id },
  };
  await messaging.exchange(request, 'joinUserChannelResponse', EXCHANGE_TIMEOUT_MS);
}

/**
 * Tells the program, which the desk knows still, the user channel that it is on there, unless that is the
 * one it was `told`, and returns it. The user may have picked another while the program could not hear.
 */
async function followDesk(
  fdc3: DesktopAgent,
  messaging: QordiaMessaging,
  told: string | null | undefined,
): Promise<string | null> {
  // The agent then finds the event's channel at once, before its listeners ask for that channel's context.
  await fdc3.getUserChannels();
  const request = {
    type: 'getCurrentChannelRequest' as const,
    meta: messaging.createMeta(),
    payload: {},
  };
  const answer = await messaging.exchange<
    Extract<AgentMessage, { type: 'getCurrentChannelResponse' }>
  >(request, 'getCurrentChannelResponse', EXCHANGE_TIMEOUT_MS);
  const currentChannelId = answer.payload.channel?.id ?? null;
  if (currentChannelId !== told) {
    const meta = { eventUuid: messaging.createUUID(), timestamp: new Date() };
    messaging.receive({ type: 'channelChangedEvent', meta, payload: { currentChannelId } });
    await messaging.delivered();
  }
  return currentChannelId;
}

/** Adds the app channel that `message` gives the program, if it gives one, to `channels`. */
function noteAppChannel(message: Heard, channels: Set<string>): void {
  if (message.type === 'getOrCreateChannelResponse') {
    const { channel } = message['payload'] as { channel?: { id: string; type: string } };
    if (channel?.type === 'app') {
      channels.add(channel.id);
    }
  }
}
