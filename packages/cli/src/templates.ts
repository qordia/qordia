/**
 * The templates `qordia create` and `qordia add` write from: the folders of `templates/` in the
 * repository, which the CLI's package holds. A template's text and file names are changed as they
 * are written, such as by {@link filled}, and `_gitignore` becomes `.gitignore`, which npm would
 * leave out of the package.
 */
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { filesBelow } from './files';
import { ownFile } from './own';

/** Where the templates are: in the CLI's package, or else, in the repository, its own. */
const TEMPLATES = ['../templates/', '../../../templates/'];
/** The most files a template has, which writing one never reads past. */
const MOST_FILES = 256;
const PLACEHOLDER = /\{\{(\w+)\}\}/g;
/** Files whose text is changed. */
const TEXT = /\.(?:json|js|jsx|ts|tsx|vue|svelte|html|css|md|toml|cs|csproj|rs|yml)$|_gitignore$/;

/** The folder of the template `name`, in the CLI's package. */
export function templateFolder(name: string): string {
  for (const base of TEMPLATES) {
    const folder = fileURLToPath(ownFile(`${base}${name}/`));
    if (existsSync(folder)) return folder;
  }
  throw new Error(`this qordia CLI has no template ${name}: install it again`);
}

/**
 * Writes the files of the template folders `from`, the later over the earlier, into `into`, with
 * their text and names changed by `change`.
 */
export function writeTemplate(
  from: readonly string[],
  into: string,
  change: (text: string) => string,
): void {
  for (const folder of from) {
    for (const path of filesBelow(folder, MOST_FILES)) {
      const target = change(path).replace(/(^|\/)_gitignore$/, '$1.gitignore');
      const bytes = readFileSync(join(folder, path));
      const text = TEXT.test(path) ? change(bytes.toString('utf8')) : undefined;
      mkdirSync(dirname(join(into, target)), { recursive: true });
      writeFileSync(join(into, target), text ?? bytes);
    }
  }
}

/**
 * A change that gives each `{{key}}` placeholder the value of `key`. A placeholder with no value is
 * a mistake in a template.
 */
export function filled(values: Readonly<Record<string, string>>): (text: string) => string {
  return (text) =>
    text.replace(PLACEHOLDER, (_, key: string) => {
      const value = values[key];
      if (value === undefined) throw new Error(`the template has {{${key}}}, which nothing fills`);
      return value;
    });
}

/** `my-desk` as a person reads it: `My Desk`. */
export function titleOf(name: string): string {
  const words = name.split('-').filter((word) => word !== '');
  return words.map((word) => word.charAt(0).toUpperCase() + word.slice(1)).join(' ');
}
