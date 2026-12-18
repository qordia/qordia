/**
 * `qordia storage`: the programs of the storage packages a desk installs, `@qordia/storage-server`
 * and `@qordia/storage-conformance`.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { installedFolder } from './files';

/**
 * The program `bin` of the package `name`, in the nearest `node_modules` at or above `from` that
 * holds it. Fails, saying how to install it, if none does. Neither package exports its
 * `package.json`, so Node.js cannot resolve it for the CLI.
 */
export function packageProgram(from: string, name: string, bin: string): string {
  const folder = installedFolder(from, name);
  if (folder === undefined) {
    throw new Error(`${name} is not installed here: npm install --save-dev ${name}`);
  }
  const manifest = join(folder, 'package.json');
  const { bin: programs = {} } = JSON.parse(readFileSync(manifest, 'utf8')) as {
    bin?: Record<string, string>;
  };
  const program = programs[bin];
  if (program === undefined) throw new Error(`${manifest} has no program ${bin}`);
  return join(folder, program);
}
