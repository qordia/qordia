/**
 * `qordia package`: a desk for a web server, which the runtime opens from there by its URL. The
 * folder holds the manifest as it is, byte for byte, and each file and folder of the desk it names,
 * as an installer does beside the runtime.
 */
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from 'node:fs';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { checkDesk, type CheckedDesk } from './engine';
import { filesBelow, isInside, removeFolder } from './files';
import { describeIssues } from './issues';
import { checkPlace, signDesk } from './sign';

/** Where a desk is checked as one on a web server when no URL is given. */
const SOMEWHERE = 'https://desks.example/';
/** The most files the desk's folders that it names may hold together. */
export const MOST_FILES = 20_000;
/** The file `qordia package` writes in each folder it writes, so that it empties only those. */
const MARK = '.qordia-package';

export interface SharedOptions {
  /** The folder to write, `dist/web` beside the manifest unless given. */
  readonly out?: string | undefined;
  /** Where it will be published: its folder, ending in `/`, or the manifest's URL. */
  readonly url?: string | undefined;
  /** A private key that signs the desk for `url`. */
  readonly key?: string | undefined;
}

/**
 * Writes the desk of the manifest `manifest` into `out` for a web server and, with `url`, the
 * shortcuts that open it from there beside `out`. Returns what to tell the user.
 */
export async function packageShared(manifest: string, options: SharedOptions): Promise<string[]> {
  const name = basename(manifest);
  const at = options.url === undefined ? undefined : checkPlace(options.url, name);
  if (options.key !== undefined && at === undefined) {
    throw new Error('--key signs the desk for where it is published: give its --url too');
  }
  const bytes = readFileSync(manifest);
  const desk = await checked(manifest, bytes);
  const published = new URL(name, at ?? SOMEWHERE).href;
  const there = await checked(manifest, bytes, published, 'From a web server, ');
  const out = resolve(options.out ?? join(dirname(manifest), 'dist', 'web'));
  const files = filesOf(manifest, desk, out);
  clearOut(out);
  for (const [from, to] of files) copy(from, to);
  writeFileSync(join(out, name), bytes);
  const notes = [
    `Wrote the desk for a web server in ${out}: publish the folder as it is.`,
    ...cautions(there),
  ];
  if (at === undefined) {
    notes.push('Give --url with where it will be, for the link that opens it there.');
    return notes;
  }
  if (options.key !== undefined) {
    notes.push(`Signed it for ${published}, in ${signDesk(options.key, at, join(out, name))}.`);
  }
  notes.push(...writeShortcuts(dirname(out), desk.id, published));
  return notes;
}

/** What a desk that opens from a web server cannot do there, or only where policy allows it. */
function cautions({ unreachable, natives }: CheckedDesk): string[] {
  const agents =
    `From there its agents cannot call ${unreachable.join(', ')} of agents.endpoints: a desk from ` +
    "a web server reaches no model or MCP server on its user's computer. An installer's does.";
  const programs =
    'From there its native apps start only on a computer whose policy lists their programs, in ' +
    'AllowedNativeApps, and says which desks open.';
  return [...(unreachable.length > 0 ? [agents] : []), ...(natives ? [programs] : [])];
}

/**
 * The desk of the manifest `file`, whose bytes are `bytes`, as the runtime reads it from
 * `location`, by default the file. Fails with its problems, or with the npm packages it names that
 * the runtime does not hold, as nothing installs them beside a packaged desk.
 */
export async function checked(
  file: string,
  bytes: Uint8Array,
  location = pathToFileURL(file).href,
  where = '',
): Promise<CheckedDesk> {
  const desk = await checkDesk(bytes, location);
  const text = new TextDecoder().decode(bytes);
  if (desk.issues.length > 0) {
    throw new Error(`${where}the desk has problems:\n${describeIssues(file, text, desk.issues)}`);
  }
  const packages = desk.packages.map(({ path, name }) => ({
    path,
    problem: `\`${name}\` is an npm package, which nothing installs beside a packaged desk`,
    fix:
      'pin its .tgz: give the URL and hash `npm view <package> dist.tarball dist.integrity` ' +
      'prints as its `source` and `integrity`, or copy it into a folder of the desk and name that',
  }));
  if (packages.length > 0) {
    throw new Error(`The desk names packages:\n${describeIssues(file, text, packages)}`);
  }
  return desk;
}

/**
 * Each file the desk of `manifest` names, and each in the folders it names but dotfiles such as `.env`
 * and, except beside a program, what npm installed, with where it goes in `out`. Fails on one that is
 * not there, an app whose folder is the desk's own, and an `out` inside one of them.
 */
export function filesOf(manifest: string, desk: CheckedDesk, out: string): [string, string][] {
  const folder = dirname(manifest);
  if (isInside(out, folder)) throw new Error(`${out} holds the desk: name another with --out`);
  // By where each goes, so that a folder two apps name is copied once.
  const files = new Map<string, string>();
  for (const local of desk.local) {
    const from = checkedLocal(manifest, local, out);
    const to = join(out, relative(folder, from));
    const skip = local.program ? isHidden : leftOut;
    const below = local.url.endsWith('/') ? filesBelow(from, MOST_FILES, skip) : [''];
    for (const file of below) files.set(join(to, file), join(from, file));
    if (files.size > MOST_FILES) {
      throw new Error(`the desk's folders hold over ${String(MOST_FILES)} files`);
    }
  }
  return [...files].map(([to, from]) => [from, to]);
}

/** What is left out of a folder of the desk: what npm installed, and what is hidden. */
function leftOut(name: string): boolean {
  return isHidden(name) || name === 'node_modules';
}

/** Whether `name` is a dotfile's, such as `.env`, which may hold secrets. */
function isHidden(name: string): boolean {
  return name.startsWith('.');
}

/**
 * The path of the file or folder `local` of the desk of `manifest`, once it is there, it is not an
 * app's page or program in the desk's own folder, and `out` is not inside it.
 */
function checkedLocal(
  manifest: string,
  { path, url, entry }: CheckedDesk['local'][number],
  out: string,
) {
  const from = fileURLToPath(url);
  const missing = entry === undefined ? from : fileURLToPath(entry);
  if (!existsSync(missing)) throw new Error(notThere(manifest, path, missing, entry !== undefined));
  if (entry !== undefined && resolve(from) === dirname(manifest)) {
    throw new Error(
      `${path} of ${manifest} names a file in the desk's own folder, so the app would be the ` +
        'whole desk: put the app in a folder of its own, such as apps/<app>/dist, and name it there',
    );
  }
  if (isInside(from, out)) throw new Error(`${out} is inside ${from}: name another with --out`);
  return from;
}

function notThere(manifest: string, path: string, missing: string, ofApp: boolean): string {
  const fix = ofApp
    ? 'build the apps first, with `npm run build`, which `npm run package` runs'
    : 'put it there, or change the manifest';
  return `${path} of ${manifest} names ${missing}, which is not there: ${fix}`;
}

/**
 * Empties `out`, if it is empty or `qordia package` wrote it, and marks it as written by it, so
 * that it never empties a folder it did not write, such as a desk's.
 */
export function clearOut(out: string): void {
  if (existsSync(out) && readdirSync(out).length > 0 && !existsSync(join(out, MARK))) {
    throw new Error(
      `${out} holds files qordia package did not write: move them, or name another folder`,
    );
  }
  removeFolder(out);
  mkdirSync(out, { recursive: true });
  writeFileSync(
    join(out, MARK),
    'qordia package wrote this folder, and empties it to write it again.\n',
  );
}

/** Copies the file `from` to `to`. */
export function copy(from: string, to: string): void {
  mkdirSync(dirname(to), { recursive: true });
  copyFileSync(from, to);
}

/**
 * Writes, into `folder`, the shortcuts that open the desk `id` from `manifest`, its URL: a `.url`
 * for Windows and a `.webloc` for macOS. Returns what to tell the user.
 */
function writeShortcuts(folder: string, id: string, manifest: string): string[] {
  const link = `qordia://launch?manifest=${encodeURIComponent(manifest)}`;
  const windows = join(folder, `${id}.url`);
  const mac = join(folder, `${id}.webloc`);
  writeFileSync(windows, `[InternetShortcut]\r\nURL=${link}\r\n`);
  writeFileSync(mac, webloc(link));
  return [`Its users open it with ${link}`, `which ${windows} and ${mac} open.`];
}

/** A macOS `.webloc`, a property list, that opens `link`. */
function webloc(link: string): string {
  const escaped = link.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">',
    '<plist version="1.0">',
    `<dict><key>URL</key><string>${escaped}</string></dict>`,
    '</plist>',
    '',
  ].join('\n');
}
