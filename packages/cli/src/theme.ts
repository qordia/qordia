/**
 * `qordia theme validate`, which checks a theme's folder as the runtime checks the theme, and
 * `qordia theme new`, which starts a theme from Qordia's default theme.
 */
import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';

import {
  type ThemeIssue,
  type ThemeReport,
  defaultThemeFiles,
  validateFolder,
} from '@qordia/theme/engine';

import { type Npm, npm, packedFiles } from './npm';

/**
 * What `qordia theme validate` finds in the theme in `folder`: each problem with its fix, then a
 * line that sums them up, and whether it passes. A folder with a `package.json` is checked as npm
 * would install it, by the files `run` says npm packs. It fails text below WCAG 2.2 AA contrast
 * too, which the runtime only logs.
 */
export async function checkTheme(
  folder: string,
  run: Npm = npm,
): Promise<{ text: string; passed: boolean }> {
  const { report } = await readTheme(folder, run);
  const { errors, warnings } = report;
  const lines = issueLines(report);
  const passed = lines.length === 0;
  const count = (n: number, what: string) => `${String(n)} ${what}${n === 1 ? '' : 's'}`;
  const sum = `${count(errors.length, 'error')} and ${count(warnings.length, 'warning')}`;
  lines.push(passed ? 'The theme passes.' : `The theme does not pass: ${sum}.`);
  return { text: lines.join('\n'), passed };
}

/**
 * What the runtime finds in the theme in `folder`, and the files read: those `run` says npm packs
 * when the folder has a `package.json`, as npm would install it, or else every file in it.
 */
export async function readTheme(
  folder: string,
  run: Npm,
): Promise<{ files: string[] | undefined; report: ThemeReport }> {
  const files = existsSync(join(folder, 'package.json')) ? packedFiles(folder, run) : undefined;
  return { files, report: await validateFolder(folder, files) };
}

/** Each problem `report` finds, with its fix. */
export function issueLines({ errors, warnings }: ThemeReport): string[] {
  return [...errors.map(line('Error')), ...warnings.map(line('Warning'))];
}

function line(kind: string): (issue: ThemeIssue) => string {
  return ({ path, problem, fix }) => `${kind}: ${path}: ${problem}\n  Fix: ${fix}`;
}

/**
 * Writes a theme in `folder`, which must be new or empty: Qordia's default theme, with the id and
 * the name of the folder's name. Gives the theme's id.
 */
export async function newTheme(folder: string): Promise<string> {
  const root = resolve(folder);
  if (existsSync(root) && readdirSync(root).length > 0) {
    throw new Error(`${root} is not empty`);
  }
  const files = { ...(await defaultThemeFiles()) };
  const name = basename(root);
  const id = themeId(name);
  const manifest = JSON.parse(new TextDecoder().decode(files[MANIFEST])) as Record<string, unknown>;
  const named = JSON.stringify({ ...manifest, id, name }, null, 2);
  files[MANIFEST] = new TextEncoder().encode(`${named}\n`);
  for (const [path, bytes] of Object.entries(files)) {
    const at = join(root, path);
    mkdirSync(dirname(at), { recursive: true });
    writeFileSync(at, bytes);
  }
  return id;
}

const MANIFEST = 'qordia-theme.json';

/**
 * A theme id from `name`: lowercase letters and digits with `.` and `-` inside, at most 56
 * characters, any other character a `-`.
 */
export function themeId(name: string): string {
  const edges = /^[.-]+|(?<![.-])[.-]+$/g;
  const id = name
    .toLowerCase()
    .replace(/[^a-z0-9.-]+/g, '-')
    .replace(edges, '');
  return id.slice(0, 56).replace(edges, '') || 'theme';
}
