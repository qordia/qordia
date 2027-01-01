import { readFile, readdir } from 'node:fs/promises';
import { isAbsolute, join } from 'node:path';

import { type BridgeFile, QordiaError } from '@qordia/protocol';

/** Where a desk's bridge listens, and the secret this program gives it. */
export interface Found {
  url: string;
  secret: string;
}

/** What a program looks for: the app it is, and which desk, if more than one has the app. */
export interface Wanted {
  appId?: string | undefined;
  desk?: string | undefined;
}

/** Where the program looks: the folder of the bridge files and its environment. */
export interface Place {
  folder: string;
  env: Record<string, string | undefined>;
  /** Whether the process `pid` runs. */
  running(pid: number): boolean;
}

/**
 * The folder of the bridge files on `platform`, under the folder for local data that the runtime
 * uses, for the user whose home is `home` and whose environment is `env`.
 */
export function bridgeFolder(
  platform: NodeJS.Platform,
  env: Record<string, string | undefined>,
  home: string,
): string {
  const xdg = env['XDG_DATA_HOME'];
  const local =
    platform === 'win32'
      ? (env['LOCALAPPDATA'] ?? join(home, 'AppData', 'Local'))
      : platform === 'darwin'
        ? join(home, 'Library', 'Application Support')
        : xdg !== undefined && isAbsolute(xdg)
          ? xdg
          : join(home, '.local', 'share');
  return join(local, 'app.qordia.desktop', 'bridge');
}

/** The native app that the runtime started this program as, if it did. */
export function startedAs(env: Place['env']): string | undefined {
  return env['QORDIA_APP_ID'];
}

/**
 * The desk to join as `wanted.appId`, or undefined while none runs. Without an app, the program is an
 * extension, which joins the desk that started it. What the runtime started as the app joins that desk with
 * the secret of its start while the desk runs, and after that any desk that has the app, as others do.
 * Throws `invalid_input` when more than one desk has the app and `wanted.desk` does not say which.
 */
export async function find(wanted: Wanted, place: Place): Promise<Found | undefined> {
  const { appId, desk } = wanted;
  if (appId === undefined) {
    return ofExtension(place.env);
  }
  const files = (await bridgeFiles(place.folder)).filter(
    (file) => (desk === undefined || file.desk.id === desk) && place.running(file.pid),
  );
  const started = appId === startedAs(place.env) ? given(place.env) : undefined;
  if (started !== undefined && files.some(({ url }) => url === started.url)) {
    return started;
  }
  const fit = files.filter((file) => file.apps[appId] !== undefined);
  const [first, second] = fit;
  if (second !== undefined) {
    const desks = fit.map((file) => file.desk.id).join(', ');
    const message = `more than one running desk has the app ${appId} (${desks}): give \`desk\``;
    throw new QordiaError({ code: 'invalid_input', message });
  }
  const secret = first?.apps[appId];
  return first === undefined || secret === undefined ? undefined : { url: first.url, secret };
}

/** Whether the process `pid` runs: one that the user may not signal runs too. */
export function running(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return (error as NodeJS.ErrnoException).code === 'EPERM';
  }
}

/** The bridge and secret that the runtime put in the environment of a program it started. */
function given(env: Place['env']): Found | undefined {
  const url = env['QORDIA_BRIDGE_URL'];
  const secret = env['QORDIA_BRIDGE_SECRET'];
  return url === undefined || secret === undefined ? undefined : { url, secret };
}

/** The same for an extension, which has no app. */
function ofExtension(env: Place['env']): Found {
  const found = given(env);
  if (found === undefined) {
    const message = 'give `appId`: only a program that the runtime started joins without one';
    throw new QordiaError({ code: 'invalid_input', message });
  }
  return found;
}

/** The bridge files in `folder` that can be read. */
async function bridgeFiles(folder: string): Promise<BridgeFile[]> {
  const names = await readdir(folder).catch(() => []);
  const json = names.filter((name) => name.endsWith('.json'));
  const files = await Promise.all(json.map((name) => bridgeFile(join(folder, name))));
  return files.filter((file) => file !== undefined);
}

/** The bridge file at `path`, unless it cannot be read or is not one. */
async function bridgeFile(path: string): Promise<BridgeFile | undefined> {
  try {
    const file = JSON.parse(await readFile(path, 'utf8')) as Partial<BridgeFile> | null;
    const whole =
      typeof file?.url === 'string' &&
      typeof file.pid === 'number' &&
      typeof file.apps === 'object' &&
      typeof file.desk?.id === 'string';
    return whole ? (file as BridgeFile) : undefined;
  } catch {
    return undefined;
  }
}
