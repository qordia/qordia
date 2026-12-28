/**
 * `qordia add agent --client` and `qordia remove agent`: an MCP client, such as Claude Desktop, as an
 * agent of a desk. The agent is an app in the desk's manifest, and the client starts
 * `@qordia/mcp-server` as it, which its settings say.
 */
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

import { checkName, checkOpens, issuesOf, listed, readDesk } from './adding';
import { type App, agentEntry, appsOf, readsNothing } from './agent-entry';
import { editedJson } from './files';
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

/** The page of an app that is an npm package, whose name it gives. */
const PACKAGE_PAGE = /^node_modules\/((?:@[^/]+\/)?[^/]+)\//;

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
    if (app.type !== 'other' || app.agent === undefined) {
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
  await checkOpens(manifest, changed, `with the agent ${name}`);
  const settings = setUp(name, client, id, computer, install);
  const lines = [
    `Adding the agent ${name} to ${manifest}:`,
    shown(entry),
    ...signAgain(manifest),
    ...readsNothing(entry),
  ];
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
 * `computer`, but for settings that it cannot read, which it names. It leaves the agent's code and
 * the endpoints that it called.
 */
export async function removeAgent(
  name: string,
  manifest: string,
  computer: Computer,
): Promise<string[]> {
  const { text, desk, id } = readDesk(manifest);
  const apps = appsOf(desk);
  const at = apps.findIndex((app) => app.appId === name && app.agent !== undefined);
  const without = at === -1 ? text : editedJson(text, ['apps', at], undefined);
  // A desk that does not open anyway may lose it.
  if (at !== -1 && (await issuesOf(manifest, text)).length === 0) {
    await checkOpens(manifest, without, `without the agent ${name}`);
  }
  const { lines, skipped } = removeServers(name, id, computer);
  if (at !== -1) {
    writeFileSync(manifest, without);
    lines.push(`Removed the agent ${name} from ${manifest}.`, ...signAgain(manifest));
    lines.push(...leftOf(name, manifest, apps[at] ?? {}));
  }
  if (lines.length === 0) {
    const none = `the desk has no agent ${name}, and no client's settings name it`;
    throw new Error([none, ...skipped].join('\n'));
  }
  return [...lines, ...skipped];
}

/** What the desk of `manifest` still has of the agent `name`, whose entry was `app`. */
function leftOf(name: string, manifest: string, { details, agent }: App): string[] {
  const code = join(dirname(manifest), 'apps', name);
  const lines = existsSync(code) ? [`Its code is still in ${code}: delete it if you like.`] : [];
  const [, installed] = PACKAGE_PAGE.exec(String(details?.url)) ?? [];
  if (installed !== undefined) {
    lines.push(`Its package is still installed: npm uninstall ${installed} takes it away.`);
  }
  const endpoints = agent?.endpoints ?? [];
  if (endpoints.length > 0) {
    lines.push(`The desk's agents.endpoints still has what it called: ${endpoints.join(', ')}.`);
  }
  return lines;
}

/**
 * Takes the server that joins the desk `deskId` as `name` out of the settings of each client on
 * `computer`. Says which it did, and why it `skipped` those that it cannot read.
 */
function removeServers(name: string, deskId: string, computer: Computer) {
  const server = serverName(deskId);
  const lines: string[] = [];
  const skipped: string[] = [];
  for (const client of Object.keys(CLIENTS) as ClientName[]) {
    const file = settingsFile(client, computer);
    if (file === undefined) continue;
    try {
      const { text, now } = readServers(file);
      if (startsServer(now[server], name, deskId)) {
        // The last one goes with the comma that may follow it.
        const [path, left] =
          Object.keys(now).length === 1
            ? [['mcpServers'], {}]
            : [['mcpServers', server], undefined];
        writeFileSync(file, editedJson(text, path, left));
        lines.push(`Removed the server ${server} from ${file}.`);
      }
    } catch (error) {
      skipped.push((error as Error).message);
    }
  }
  return { lines, skipped };
}

function shown(value: object): string {
  return JSON.stringify(value, null, 2);
}
