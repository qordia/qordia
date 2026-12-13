/** `qordia theme validate`: checks a theme's folder as the runtime checks the theme. */
import { existsSync } from 'node:fs';
import { join } from 'node:path';

import { type ThemeIssue, validateFolder } from '@qordia/theme/engine';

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
  const files = existsSync(join(folder, 'package.json')) ? packedFiles(folder, run) : undefined;
  const { errors, warnings } = await validateFolder(folder, files);
  const lines = [...errors.map(line('Error')), ...warnings.map(line('Warning'))];
  const passed = lines.length === 0;
  const count = (n: number, what: string) => `${String(n)} ${what}${n === 1 ? '' : 's'}`;
  const sum = `${count(errors.length, 'error')} and ${count(warnings.length, 'warning')}`;
  lines.push(passed ? 'The theme passes.' : `The theme does not pass: ${sum}.`);
  return { text: lines.join('\n'), passed };
}

function line(kind: string): (issue: ThemeIssue) => string {
  return ({ path, problem, fix }) => `${kind}: ${path}: ${problem}\n  Fix: ${fix}`;
}
