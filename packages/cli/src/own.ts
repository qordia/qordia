/**
 * Files of the CLI's own package, beside `dist/` and `src/`, read when it runs: a release fills
 * `runtime-keys.json` without building the CLI again.
 */
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

/**
 * The file at `path` from `dist/` or `src/`, where the CLI's modules are. `path` is not a literal in
 * `new URL`, which Vite would rewrite.
 */
export function ownFile(path: string): URL {
  return new URL(path, import.meta.url);
}

/**
 * The folder `name` of the CLI's package, which its build copies from the repository's, such as
 * `templates/desk`.
 */
export function shippedFolder(name: string): string {
  const folder = fileURLToPath(ownFile(`../${name}/`));
  if (!existsSync(folder)) throw new Error(`this qordia CLI has no ${name}: install it again`);
  return folder;
}

/** The CLI's version, which is the version of the runtime it runs unless a desk names another. */
export function ownVersion(): string {
  const { version } = JSON.parse(readFileSync(ownFile('../package.json'), 'utf8')) as {
    version: string;
  };
  return version;
}

/** The keys this CLI trusts to sign runtimes, as a JSON Web Key Set. */
export function trustedKeys(): string {
  return readFileSync(ownFile('../runtime-keys.json'), 'utf8');
}
