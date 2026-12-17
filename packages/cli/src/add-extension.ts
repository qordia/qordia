/**
 * `qordia add extension`: a new extension of a desk, a program the desk starts, from one of the
 * templates in `templates/extension-*`, renamed for the desk.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

import { engine } from './engine';
import { folderOf } from './extension';
import { editedJson } from './files';
import { signAgain } from './sign';
import { templateFolder, titleOf, writeTemplate } from './templates';

/** Each language an extension may be in, and what builds it, if anything does. */
export const LANGUAGES = {
  node: undefined,
  rust: 'cargo build --release',
  dotnet: 'dotnet publish -c Release -o publish',
} as const;
export type Language = keyof typeof LANGUAGES;

/** An extension's name: what its folder, and the end of its module's id, are. */
const NAME = /^[a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?$/;

export interface AddedExtension {
  /** Its folder. */
  readonly folder: string;
  /** Its module's id. */
  readonly id: string;
  /** What to do next. */
  readonly notes: string[];
}

/**
 * Writes the extension `name` in `language` into `extensions/<name>` beside the desk's manifest at
 * `manifest`, and names it in the manifest's `extensions`. Its module's id is `<desk id>.<name>`,
 * and its package's name `<desk id>-<name>`.
 */
export async function addExtension(
  name: string,
  language: Language,
  manifest: string,
): Promise<AddedExtension> {
  if (!NAME.test(name)) {
    throw new Error(
      `${JSON.stringify(name)} is not an extension's name: up to 32 lowercase letters, digits ` +
        'and hyphens, starting and ending with a letter or a digit, such as pricer',
    );
  }
  const text = readFileSync(manifest, 'utf8');
  const parsed = JSON.parse(text) as Desk;
  const desk = deskId(parsed, manifest);
  const id = `${desk}.${name}`;
  if (!(await engine()).isModuleId(id)) {
    throw new Error(
      `${id}, the desk's id and the name, is not a module's id: use a shorter name, and check ` +
        "the desk's platform.id",
    );
  }
  const source = `./extensions/${name}`;
  const folder = join(dirname(manifest), 'extensions', name);
  if (existsSync(folder)) throw new Error(`${folder} is there already: name another extension`);
  // Before anything is written, so a manifest it cannot change leaves no folder behind.
  const changed = listed(text, parsed, { source });
  const template = templateFolder(`extension-${language}`);
  writeTemplate([template], folder, renamed(template, id, `${desk}-${name}`));
  const module = join(folder, 'qordia-module.json');
  writeFileSync(module, editedJson(readFileSync(module, 'utf8'), ['title'], titleOf(name)));
  writeFileSync(manifest, changed);
  const build = LANGUAGES[language];
  const notes =
    build === undefined ? [] : [`Build it before the desk starts it: in ${folder}, ${build}`];
  return { folder, id, notes: [...notes, ...signAgain(manifest)] };
}

/** A desk's manifest, as far as the command reads it. */
interface Desk {
  platform?: { id?: unknown };
  extensions?: unknown;
}

/** The id of the desk whose manifest at `path` is `desk`. */
function deskId(desk: Desk, path: string): string {
  const id = desk.platform?.id;
  if (typeof id !== 'string')
    throw new Error(`${path} is not a desk's manifest: it has no platform.id`);
  return id;
}

/**
 * The change that renames the extension of the `template` folder: its module's id to `id`, and its
 * package's name, as npm and `qordia extension pack` write it, to `name`.
 */
function renamed(template: string, id: string, name: string): (text: string) => string {
  const read = (file: string) => JSON.parse(readFileSync(join(template, file), 'utf8')) as unknown;
  const { id: from } = read('qordia-module.json') as { id: string };
  const { name: scoped } = read('package.json') as { name: string };
  const flat = folderOf(scoped);
  const names: [string, string][] = [
    [from, id],
    [scoped, name],
    [flat, name],
  ];
  return (text) => names.reduce((changed, [was, now]) => changed.replaceAll(was, now), text);
}

/** The manifest's `text`, which is `desk`, with `entry` last in its `extensions`. */
function listed(text: string, desk: Desk, entry: { source: string }): string {
  if (desk.extensions !== undefined && !Array.isArray(desk.extensions)) {
    throw new Error("the desk's manifest has extensions that are not a list");
  }
  return desk.extensions === undefined
    ? editedJson(text, ['extensions'], [entry])
    : editedJson(text, ['extensions', -1], entry, true);
}
