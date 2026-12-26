/**
 * `qordia add extension`: a new extension of a desk, a program the desk starts, from one of the
 * templates in `templates/extension-*`, renamed for the desk.
 */
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { type Added, checkOpens, listed, moduleId, newFolder, readDesk } from './adding';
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

export interface AddedExtension extends Added {
  /** Its module's id. */
  readonly id: string;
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
  const folder = newFolder(manifest, 'extensions', name, 'pricer');
  const { text, desk, id: deskId } = readDesk(manifest);
  const id = await moduleId(deskId, name);
  // Before anything is written, so a manifest it cannot change leaves no folder behind.
  const changed = listed(text, desk, 'extensions', { source: `./extensions/${name}` });
  await checkOpens(manifest, changed, `with the extension ${name}`);
  const template = templateFolder(`extension-${language}`);
  writeTemplate([template], folder, renamed(template, id, `${deskId}-${name}`));
  const module = join(folder, 'qordia-module.json');
  writeFileSync(module, editedJson(readFileSync(module, 'utf8'), ['title'], titleOf(name)));
  writeFileSync(manifest, changed);
  const build = LANGUAGES[language];
  const notes =
    build === undefined ? [] : [`Build it before the desk starts it: in ${folder}, ${build}`];
  return { folder, id, notes: [...notes, ...signAgain(manifest)] };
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
