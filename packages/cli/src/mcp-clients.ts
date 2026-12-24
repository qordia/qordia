/** The MCP clients that `qordia add agent` sets up: where each keeps its settings, and what they say. */
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { isDeepStrictEqual } from 'node:util';

import { type ParseError, parse } from 'jsonc-parser';

import { isObject } from './files';
import { ownVersion } from './own';

const SERVER = '@qordia/mcp-server';
/** An id that a shell takes as it is. */
const PLAIN = /^\w[\w.@-]*$/;

/** The clients, and what people call them. */
export const CLIENTS = {
  claude: 'Claude Desktop',
  vscode: 'VS Code',
  cursor: 'Cursor',
  other: 'any other, whose settings are only printed',
} as const;

export type ClientName = keyof typeof CLIENTS;

/** The computer whose clients are set up, and its user's folders. */
export interface Computer {
  readonly platform: NodeJS.Platform;
  readonly home: string;
  readonly env: Readonly<Record<string, string | undefined>>;
}

export function thisComputer(): Computer {
  // A variable that is set to nothing names no folder.
  const env = Object.fromEntries(Object.entries(process.env).filter(([, value]) => value !== ''));
  return { platform: process.platform, home: homedir(), env };
}

/** The name of the desk `deskId`'s server in the settings of a client. */
export function serverName(deskId: string): string {
  return `qordia-${deskId}`;
}

/**
 * The server in the settings of `client` that joins the desk `deskId` as the agent `name`: this CLI's
 * version of it, as a desk and its server are made for each other.
 */
export function serverFor(
  name: string,
  client: ClientName,
  deskId: string,
  { platform }: Computer,
): object {
  for (const id of [name, deskId]) {
    if (!PLAIN.test(id)) throw new Error(`${JSON.stringify(id)} is no id for a command line`);
  }
  const npx = ['npx', '-y', `${SERVER}@${ownVersion()}`, '--app', name, '--desk', deskId];
  // Windows starts npx, a script, only through a shell.
  const [command, ...args] = platform === 'win32' ? ['cmd', '/c', ...npx] : npx;
  const kinds = { claude: {}, vscode: { type: 'stdio' }, cursor: { type: 'stdio' }, other: {} };
  return { ...kinds[client], command, args, ...(client === 'vscode' && { tools: ['*'] }) };
}

/**
 * Whether `server`, in a client's settings, starts Qordia's as `name` on the desk `deskId`, or on any,
 * as it does for a desk that opens from a URL.
 */
export function startsServer(server: unknown, name: string, deskId: string): boolean {
  const args: unknown = isObject(server) ? server['args'] : undefined;
  if (!Array.isArray(args)) return false;
  const at = args.findIndex((arg) => String(arg).startsWith(`${SERVER}@`));
  const given: unknown[] = args.slice(at + 1);
  const app = ['--app', name];
  return (
    at !== -1 &&
    [app, [...app, '--desk', deskId]].some((expected) => isDeepStrictEqual(given, expected))
  );
}

/** The settings in `file`, if any, and the servers that they list. */
export function readServers(file: string): { text: string; now: Record<string, unknown> } {
  const text = existsSync(file) ? readFileSync(file, 'utf8') : '';
  if (text.trim() === '') return { text: '{}', now: {} };
  const errors: ParseError[] = [];
  const settings = parse(text, errors, { allowTrailingComma: true }) as unknown;
  const servers = isObject(settings) ? (settings['mcpServers'] ?? {}) : undefined;
  if (errors.length > 0 || !isObject(servers)) {
    throw new Error(`${file} is not JSON with its servers in \`mcpServers\`, so it is not changed`);
  }
  return { text, now: servers };
}

/** The file with the settings of `client`, if the CLI knows where it keeps them. */
export function settingsFile(client: ClientName, computer: Computer): string | undefined {
  const { home, env } = computer;
  switch (client) {
    case 'claude':
      return join(claudeFolder(computer), 'claude_desktop_config.json');
    case 'vscode':
      return join(env['COPILOT_HOME'] ?? join(home, '.copilot'), 'mcp-config.json');
    case 'cursor':
      return join(home, '.cursor', 'mcp.json');
    case 'other':
      return undefined;
  }
}

/** Claude Desktop's folder. The Microsoft Store's Claude has a copy of its own, once it wrote there. */
function claudeFolder({ platform, home, env }: Computer): string {
  if (platform === 'darwin') return join(home, 'Library', 'Application Support', 'Claude');
  if (platform !== 'win32') return join(env['XDG_CONFIG_HOME'] ?? join(home, '.config'), 'Claude');
  const packages = join(env['LOCALAPPDATA'] ?? join(home, 'AppData', 'Local'), 'Packages');
  const store = (existsSync(packages) ? readdirSync(packages) : [])
    .filter((name) => name.startsWith('Claude_'))
    .map((name) => join(packages, name, 'LocalCache', 'Roaming', 'Claude'))
    .find((folder) => existsSync(join(folder, 'claude_desktop_config.json')));
  return store ?? join(env['APPDATA'] ?? join(home, 'AppData', 'Roaming'), 'Claude');
}
