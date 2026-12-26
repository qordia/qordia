/** `qordia create`: a new desk with two apps linked over FDC3, from the templates. */
import { existsSync, readdirSync } from 'node:fs';
import { basename, join } from 'node:path';

import { engine } from './engine';
import { ownVersion } from './own';
import { filled, templateFolder, titleOf, writeTemplate } from './templates';

/** Each framework a new desk's apps may be in, and the page's script, from `src/`. */
export const FRAMEWORKS = {
  react: 'main.jsx',
  vue: 'main.js',
  svelte: 'main.js',
  vanilla: 'main.js',
} as const;
export type Framework = keyof typeof FRAMEWORKS;
/** The framework of an app whose author names none. */
export const DEFAULT_FRAMEWORK: Framework = 'react';

/** The apps of a new desk, by their ids and titles. */
const APPS = [
  ['watchlist', 'Watchlist'],
  ['details', 'Details'],
] as const;
/** Writes a new desk into `folder`, which must be new or empty, with apps in `framework`. */
export async function createDesk(folder: string, framework: Framework): Promise<void> {
  const name = basename(folder);
  if (!(await engine()).isPlatformId(name)) {
    throw new Error(
      `the folder's name is the desk's id, so ${JSON.stringify(name)} must be lowercase ` +
        'letters, digits and hyphens, starting and ending with a letter or a digit, such as my-desk',
    );
  }
  if (existsSync(folder) && readdirSync(folder).length > 0) {
    throw new Error(`${folder} is not empty. Name a new folder, or empty this one`);
  }
  const version = ownVersion();
  const desk = { name, title: titleOf(name), cli: `^${version}`, runtime: version };
  writeTemplate([templateFolder('desk')], folder, filled(desk));
  // The same skills, for the AI coding tools that read `.agents/skills` and for Claude Code, which
  // reads `.claude/skills`.
  for (const tools of ['.agents', '.claude']) {
    writeTemplate([templateFolder('skills')], join(folder, tools, 'skills'), filled(desk));
  }
  for (const [id, title] of APPS) writeApp(join(folder, 'apps', id), id, title, framework);
}

/** Writes the app `id`, titled `title`, in `framework`, into `folder`, from the templates. */
export function writeApp(folder: string, id: string, title: string, framework: Framework): void {
  const app = [templateFolder('app-common'), templateFolder(`app-${framework}`)];
  writeTemplate(app, folder, filled({ name: id, title, entry: FRAMEWORKS[framework] }));
}
