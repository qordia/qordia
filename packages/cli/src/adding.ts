/**
 * What each `qordia add` of a part of the desk shares: the part's name, its new folder beside the
 * manifest, and its entry, last in a list of the manifest, the rest of which is kept as written.
 */
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { type Issue, checkDesk, engine } from './engine';
import { editedJson, isObject } from './files';
import { describeIssues } from './issues';

/** A part's name: what its folder, and the end of its module's id, are. */
const NAME = /^[a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?$/;

/** What `qordia add` wrote, and what to do next. */
export interface Added {
  readonly folder: string;
  readonly notes: string[];
}

/** A desk's manifest, as far as `qordia add` reads it. */
export interface Desk {
  readonly platform?: { id?: unknown };
  readonly apps?: unknown;
  readonly agents?: unknown;
  readonly modules?: unknown;
  readonly extensions?: unknown;
}

/** The desk's manifest at `path`: its text, what it holds, and the desk's id. */
export function readDesk(path: string): { text: string; desk: Desk; id: string } {
  const text = readFileSync(path, 'utf8');
  const desk = JSON.parse(text) as Desk;
  const id = desk.platform?.id;
  if (typeof id !== 'string') {
    throw new Error(`${path} is not a desk's manifest: it has no platform.id`);
  }
  return { text, desk, id };
}

/** Fails if `name` is not a part's name, such as `example`. */
export function checkName(name: string, example: string): void {
  if (!NAME.test(name)) {
    throw new Error(
      `${JSON.stringify(name)} is not a name: up to 32 lowercase letters, digits and hyphens, ` +
        `starting and ending with a letter or a digit, such as ${example}`,
    );
  }
}

/**
 * The new folder of the part `name` of the desk of `manifest`, in its folder `list`, such as
 * `apps`. Fails if the name is not one, such as `example`, or the folder is there.
 */
export function newFolder(manifest: string, list: string, name: string, example: string): string {
  checkName(name, example);
  const folder = join(dirname(manifest), list, name);
  if (existsSync(folder)) throw new Error(`${folder} is there already: give another name`);
  return folder;
}

/** The id of the module `name` of the desk `deskId`: `<deskId>.<name>`, if that is a module's id. */
export async function moduleId(deskId: string, name: string): Promise<string> {
  const id = `${deskId}.${name}`;
  if (!(await engine()).isModuleId(id)) {
    throw new Error(
      `${id}, the desk's id and the name, is not a module's id: use a shorter name, and check ` +
        "the desk's platform.id",
    );
  }
  return id;
}

/**
 * The manifest's `text`, which holds `desk`, with `entry` last in its list `list`, or in a new list
 * of `before` and `entry` if it has none.
 */
export function listed(
  text: string,
  desk: Desk,
  list: 'apps' | 'modules' | 'extensions' | 'agents.endpoints',
  entry: unknown,
  before: readonly unknown[] = [],
): string {
  const path = list.split('.');
  const wrong = `the desk's manifest has ${list} that are not a list`;
  let now: unknown = desk;
  for (const key of path) {
    if (now !== undefined && !isObject(now)) throw new Error(wrong);
    now = now?.[key];
  }
  if (now !== undefined && !Array.isArray(now)) throw new Error(wrong);
  return now === undefined
    ? editedJson(text, path, [...before, entry])
    : editedJson(text, [...path, -1], entry, true);
}

/** What would keep the desk of `manifest` from opening, as `text` has it. */
export async function issuesOf(manifest: string, text: string): Promise<readonly Issue[]> {
  return (await checkDesk(Buffer.from(text), pathToFileURL(manifest).href)).issues;
}

/**
 * Fails if the desk of `manifest` would not open as `text` has it, which is `how`, such as `with the
 * app blotter`.
 */
export async function checkOpens(manifest: string, text: string, how: string): Promise<void> {
  const issues = await issuesOf(manifest, text);
  if (issues.length > 0) {
    throw new Error(
      `the desk would not open ${how}, so nothing is changed:\n` +
        describeIssues(manifest, text, issues),
    );
  }
}
