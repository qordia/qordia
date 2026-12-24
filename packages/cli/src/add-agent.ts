/**
 * `qordia add agent` and `qordia remove agent`: an MCP client, such as Claude Desktop, as an agent of
 * a desk. The agent is an app in the desk's manifest, and the client starts `@qordia/mcp-server` as
 * it, which its settings say.
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

import { type Desk, checkName, listed, readDesk } from './adding';
import { checkDesk, engine } from './engine';
import { editedJson } from './files';
import { describeIssues } from './issues';
import {
  CLIENTS,
  type ClientName,
  type Computer,
  readServers,
  serverFor,
  serverName,
  settingsFile,
  startsServer,
} from './mcp-clients';
import { signAgain } from './sign';
import { titleOf } from './templates';

/** The desk's own tools that a new agent gets. */
const TOOLS = [
  'find_apps',
  'get_context',
  'list_windows',
  'share_context',
  'raise_intent',
  'open_app',
];

const READS_NOTHING =
  "None of the desk's apps says which contexts it shares, so the agent may read none. List them in " +
  'its interop.userChannels.listensFor, such as fdc3.instrument.';

/** An app of a desk's manifest, as far as an agent's entry follows from it. */
interface App {
  appId?: unknown;
  type?: unknown;
  agent?: unknown;
  interop?: {
    userChannels?: Contexts;
    appChannels?: ({ id: string } & Contexts)[];
    intents?: { listensFor?: Record<string, { agent?: unknown }> };
  };
}

interface Contexts {
  broadcasts?: string[];
  listensFor?: string[];
}

/** What a command says, a line each, and then the files that it writes. */
export interface Change {
  lines: string[];
  files: { file: string; text: string }[];
}

/**
 * What makes `name` an agent of the desk of `manifest`, unless it is one, and has `client` start the
 * server as it: with `install`, in the client's settings on `computer`. Writes nothing itself, so
 * that the user sees the server's command first.
 */
export async function addAgent(
  name: string,
  client: ClientName,
  manifest: string,
  install: boolean,
  computer: Computer,
): Promise<Change> {
  const { text, desk, id } = readDesk(manifest);
  const app = appsOf(desk).find(({ appId }) => appId === name);
  if (app !== undefined) {
    if (!isOutside(app)) {
      throw new Error(
        `the desk has an app ${name} that is no agent outside it, of the type other: give another name`,
      );
    }
    const { lines, files } = setUp(name, client, id, computer, install);
    return { lines: [`${name} is an agent of the desk already.`, ...lines], files };
  }
  checkName(name, 'claude');
  const entry = await agentEntry(name, appsOf(desk));
  const changed = listed(text, desk, 'apps', entry);
  const { issues } = await checkDesk(Buffer.from(changed), pathToFileURL(manifest).href);
  if (issues.length > 0) {
    throw new Error(
      'the desk would not open with the agent, so nothing is changed:\n' +
        describeIssues(manifest, text, issues),
    );
  }
  const settings = setUp(name, client, id, computer, install);
  const lines = [`Adding the agent ${name} to ${manifest}:`, shown(entry), ...signAgain(manifest)];
  if (entry.interop.userChannels.listensFor.length === 0) lines.push(READS_NOTHING);
  return {
    lines: [...lines, ...settings.lines],
    files: [{ file: manifest, text: changed }, ...settings.files],
  };
}

/** Writes the files of a change whose lines the user has seen. */
export function writeChange({ files }: Change): void {
  for (const { file, text } of files) {
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
}

/** What puts the server that joins as `name` in the settings of `client`, or only says it. */
function setUp(
  name: string,
  client: ClientName,
  deskId: string,
  computer: Computer,
  install: boolean,
): Change {
  const server = serverName(deskId);
  const entry = serverFor(name, client, deskId, computer);
  const servers = shown({ mcpServers: { [server]: entry } });
  const file = settingsFile(client, computer);
  if (file === undefined) {
    if (install) throw new Error(`--install writes no settings of ${client}: add the server there`);
    return { lines: ['Add this server to the settings of your MCP client:', servers], files: [] };
  }
  if (!install) {
    return {
      lines: [`Add this to ${file}, or run this again with --install:`, servers],
      files: [],
    };
  }
  const { text, now } = readServers(file);
  const before = now[server];
  if (isDeepStrictEqual(before, entry)) {
    return { lines: [`${file} has the server ${server} already.`], files: [] };
  }
  if (before !== undefined && !startsServer(before, name, deskId)) {
    throw new Error(
      `${file} has another server ${server}: remove it, or add this under another name:\n${servers}`,
    );
  }
  return {
    lines: [`Adding this to ${file}:`, servers, 'Start the client again to use it.'],
    files: [{ file, text: editedJson(text, ['mcpServers', server], entry) }],
  };
}

/**
 * Takes the agent `name` out of the desk of `manifest`, and out of the settings of each client on
 * `computer`, but for settings that it cannot read, which it names.
 */
export function removeAgent(name: string, manifest: string, computer: Computer): string[] {
  const { text, desk, id } = readDesk(manifest);
  const at = appsOf(desk).findIndex((app) => app.appId === name && isOutside(app));
  const server = serverName(id);
  const lines = [];
  const skipped = [];
  for (const client of Object.keys(CLIENTS) as ClientName[]) {
    const file = settingsFile(client, computer);
    if (file === undefined) continue;
    try {
      const { text: settings, now } = readServers(file);
      if (startsServer(now[server], name, id)) {
        // The last one goes with the comma that may follow it.
        const [path, left] =
          Object.keys(now).length === 1
            ? [['mcpServers'], {}]
            : [['mcpServers', server], undefined];
        writeFileSync(file, editedJson(settings, path, left));
        lines.push(`Removed the server ${server} from ${file}.`);
      }
    } catch (error) {
      skipped.push((error as Error).message);
    }
  }
  if (at !== -1) {
    writeFileSync(manifest, editedJson(text, ['apps', at], undefined));
    lines.push(`Removed the agent ${name} from ${manifest}.`, ...signAgain(manifest));
  }
  if (lines.length === 0) {
    const none = `the desk has no agent ${name} outside it, and no client's settings name it`;
    throw new Error([none, ...skipped].join('\n'));
  }
  return [...lines, ...skipped];
}

/**
 * The entry of the agent `name` in the manifest, beside `apps`: it may read the contexts that they
 * share, and use every intent that they mark for agents.
 */
async function agentEntry(name: string, apps: App[]) {
  const { intentTool } = await engine();
  const intents = apps.flatMap(({ appId, interop }) =>
    Object.entries(interop?.intents?.listensFor ?? {})
      .filter(([, handler]) => handler.agent !== undefined)
      // The check of the desk reports an app whose id is not one.
      .flatMap(([intent]) => intentTool(String(appId), intent) ?? []),
  );
  const user = apps.flatMap(({ interop }) => interop?.userChannels ?? []);
  const own = apps.flatMap(({ interop }) => interop?.appChannels ?? []);
  const ids = [...new Set(own.map(({ id }) => id))];
  return {
    appId: name,
    title: titleOf(name),
    type: 'other',
    details: {},
    permissions: ['windows.manage', 'apps.launch'],
    interop: {
      userChannels: { listensFor: typesOf(user) },
      ...(ids.length > 0 && {
        appChannels: ids.map((id) => ({
          id,
          listensFor: typesOf(own.filter((channel) => channel.id === id)),
        })),
      }),
    },
    agent: { tools: [...TOOLS, ...intents] },
  };
}

/** The types of the contexts that apps share on `channels`. */
function typesOf(channels: Contexts[]): string[] {
  const shared = channels.flatMap(({ broadcasts = [], listensFor = [] }) => [
    ...broadcasts,
    ...listensFor,
  ]);
  return [...new Set(shared)];
}

/** Whether `app` is an agent that a program outside the desk runs as. */
function isOutside({ type, agent }: App): boolean {
  return type === 'other' && agent !== undefined;
}

function appsOf(desk: Desk): App[] {
  return Array.isArray(desk.apps) ? (desk.apps as App[]) : [];
}

function shown(value: object): string {
  return JSON.stringify(value, null, 2);
}
