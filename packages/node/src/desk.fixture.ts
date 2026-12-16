import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import type { BridgeFile, PlatformError } from '@qordia/protocol';
import { vi } from 'vitest';
import { type WebSocket as Socket, WebSocketServer } from 'ws';

import { type ConnectOptions, type Desk, connectTo } from './desk';
import { running } from './discovery';
import type { ConnectionState } from './link';

/** A message, as tests read it. */
type Message = { type: string; meta: Record<string, string> } & Record<string, unknown>;

/** A program that a fake desk welcomed. */
interface Program {
  socket: Socket;
  instanceId: string;
  heard: Message[];
}

const USER_CHANNELS = [{ id: 'fdc3.channel.1', type: 'user', displayMetadata: { name: 'Red' } }];

/**
 * What the fake desk answers each FDC3 request with, unless a test says otherwise, with `context` as
 * the current context of every channel.
 */
function payload(request: Message, context: unknown): unknown {
  const asked = request['payload'] as Record<string, unknown>;
  switch (request.type) {
    case 'addContextListenerRequest':
    case 'addIntentListenerRequest':
    case 'addEventListenerRequest':
      return { listenerUUID: crypto.randomUUID() };
    case 'getCurrentChannelRequest':
      return { channel: null };
    case 'getUserChannelsRequest':
      return { userChannels: USER_CHANNELS };
    case 'getOrCreateChannelRequest':
      return { channel: { id: asked['channelId'], type: 'app' } };
    case 'getCurrentContextRequest':
      return context === null ? { context, metadata: null } : { context, metadata: {} };
    default:
      return {};
  }
}

/**
 * A desk's bridge for tests, on a port of its own, with its bridge file in a folder of its own. It
 * welcomes a program that gives one of its secrets, answers FDC3 requests and Qordia's calls, and
 * records what each program sends.
 */
export class FakeDesk {
  readonly folder = mkdtempSync(join(tmpdir(), 'qordia-node-'));
  readonly programs: Program[] = [];
  /** The answer to each of Qordia's calls, by command: `null` unless a test says otherwise. */
  readonly calls: Record<string, { result?: unknown; error?: PlatformError }> = {};
  /** The commands of Qordia's calls that the desk leaves unanswered. */
  readonly unanswered = new Set<string>();
  /** The error that the desk answers an FDC3 request with, by its type. */
  readonly refusals: Record<string, string> = {};
  /** The current context of every channel. */
  context: unknown = null;
  apps: Record<string, string> = { prices: 'secret-1' };
  /** Where the bridge listens, once it is open. */
  url = '';
  #server: WebSocketServer | undefined;

  readonly id = 'acme';

  /** Opens the bridge and writes its file, with new secrets each time. */
  async open(): Promise<this> {
    const server = new WebSocketServer({ host: '127.0.0.1', port: 0 });
    await new Promise((resolve) => server.once('listening', resolve));
    server.on('connection', (socket) => {
      socket.on('message', (data) => {
        this.#hear(socket, JSON.parse((data as Buffer).toString('utf8')) as Message);
      });
    });
    this.#server = server;
    const { port } = server.address() as { port: number };
    this.url = `ws://127.0.0.1:${String(port)}`;
    const file: BridgeFile = {
      desk: { id: this.id, name: 'Acme' },
      pid: process.pid,
      url: this.url,
      apps: this.apps,
    };
    writeFileSync(join(this.folder, `${this.id}.json`), JSON.stringify(file));
    return this;
  }

  /** Ends every connection as a crashed desk does, and stops listening. */
  async crash(): Promise<void> {
    for (const { socket } of this.programs) {
      socket.terminate();
    }
    const server = this.#server;
    this.#server = undefined;
    if (server !== undefined) {
      await new Promise((resolve) => {
        server.close(resolve);
      });
    }
  }

  /** Stops the desk and removes its folder. */
  async stop(): Promise<void> {
    await this.crash();
    rmSync(this.folder, { recursive: true, force: true });
  }

  /** The program that joined `nth`, from 0. */
  program(nth: number): Program {
    const program = this.programs[nth];
    if (program === undefined) {
      throw new Error(`no program ${String(nth)}`);
    }
    return program;
  }

  /** Sends `message` to `program`. */
  send(program: Program, message: Record<string, unknown>): void {
    program.socket.send(JSON.stringify(message));
  }

  /** The first message of `type` that `program` sent, once it sends one. */
  heard(program: Program, type: string): Promise<Message> {
    return vi.waitFor(() => {
      const message = program.heard.find((it) => it.type === type);
      if (message === undefined) {
        throw new Error(`the program sent no ${type}`);
      }
      return message;
    });
  }

  #hear(socket: Socket, message: Message): void {
    if (message.type === 'WSCPApplicationConnect') {
      this.#greet(socket, message);
      return;
    }
    const program = this.programs.find((it) => it.socket === socket);
    program?.heard.push(message);
    const meta = { requestUuid: message.meta['requestUuid'], timestamp: new Date().toISOString() };
    if (message.type === 'qordiaCallRequest') {
      const { command } = message['payload'] as { command: string };
      const answer = this.calls[command] ?? { result: null };
      if (!this.unanswered.has(command)) {
        socket.send(JSON.stringify({ type: 'qordiaCallResponse', meta, payload: answer }));
      }
    } else if (message.type.endsWith('Request')) {
      const type = message.type.replace(/Request$/, 'Response');
      const responseMeta = { ...meta, responseUuid: crypto.randomUUID() };
      const error = this.refusals[message.type];
      const answer = error === undefined ? payload(message, this.context) : { error };
      socket.send(JSON.stringify({ type, meta: responseMeta, payload: answer }));
    }
  }

  #greet(socket: Socket, hello: Message): void {
    const { sharedSecret } = hello['payload'] as { sharedSecret: string };
    const appId = Object.keys(this.apps).find((app) => this.apps[app] === sharedSecret);
    const meta = { ...hello.meta, timestamp: new Date().toISOString() };
    if (appId === undefined) {
      const why = 'the desk knows no such secret';
      socket.send(JSON.stringify({ type: 'WSCPConnectFailed', meta, payload: { message: why } }));
      socket.close(4401, why);
      return;
    }
    const instanceId = `${appId}-${String(this.programs.length + 1)}`;
    this.programs.push({ socket, instanceId, heard: [] });
    const implementationMetadata = { appMetadata: { appId, instanceId } };
    const payload = { protocolVersion: '1.0', implementationMetadata };
    socket.send(JSON.stringify({ type: 'WSCPDesktopAgentConnect', meta, payload }));
  }
}

/** The fake desks of a test file, and the programs that joined them, which `end` ends. */
export class Trial {
  readonly #desks: FakeDesk[] = [];
  readonly #programs: Desk[] = [];

  /** A fake desk, open unless `open` is false. */
  async desk(open = true): Promise<FakeDesk> {
    const desk = new FakeDesk();
    this.#desks.push(desk);
    return open ? desk.open() : desk;
  }

  /** A program that joined `desk` with `options`, in the environment `env`. */
  async join(
    desk: FakeDesk,
    options: ConnectOptions = { appId: 'prices' },
    env: Record<string, string> = {},
  ): Promise<Desk> {
    const place = { folder: desk.folder, env, running };
    const program = await connectTo(options, place, (url) => new WebSocket(url));
    this.#programs.push(program);
    return program;
  }

  /** Ends the programs and stops the desks. */
  async end(): Promise<void> {
    await Promise.all(this.#programs.splice(0).map((program) => program.close()));
    await Promise.all(this.#desks.splice(0).map((desk) => desk.stop()));
  }
}

/** The states that the connection of `program` goes through from now on. */
export function states(program: Desk): ConnectionState[] {
  const seen: ConnectionState[] = [];
  program.onConnectionChange((state) => seen.push(state));
  return seen;
}
