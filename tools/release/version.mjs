// `node tools/release/version.mjs`: after `changeset version`, gives the Rust workspace the CLI's
// version, which is the runtime's (docs/adr/0021-releases-and-updates.md): in Cargo.toml, which the
// runtime's Tauri config takes it from, and in Cargo.lock. Qordia's own modules ship with the
// runtime, so each module's qordia-module.json gets its package's version and the runtime's minor
// version as its `engine`, and `cargo xtask codegen` bundles the modules again. It fails for a
// version no release can have, such as a pre-release other than -alpha.N, -beta.N or -rc.N.
// `node tools/release/version.mjs --check`: fails unless all of that is so already, as CI checks.
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { run } from '../runtime/programs.mjs';
import { releaseVersion } from './build.mjs';

const CARGO = 'Cargo.toml';
/** The workspace's own version, which every crate of ours takes. */
const WORKSPACE = /(?<=\[workspace\.package\]\nversion = ")[^"]+/;
/** A module manifest's own version, and the runtimes it works with. */
const MODULE = { version: /(?<=^ {2}"version": ")[^"]+/m, engine: /(?<=^ {2}"engine": ")[^"]+/m };

const [flag, ...rest] = process.argv.slice(2);
if (rest.length > 0 || (flag !== undefined && flag !== '--check')) {
  console.error('Usage: node tools/release/version.mjs [--check]');
  process.exit(2);
}

const version = releaseVersion();
/** The runtimes Qordia's own modules work with: those of its minor version. */
const engine = `~${version.split('.').slice(0, 2).join('.')}.0`;
const stale = [
  { file: CARGO, text: replaced(CARGO, WORKSPACE, version) },
  ...readdirSync('modules')
    .map((name) => join('modules', name))
    .filter((folder) => existsSync(join(folder, 'qordia-module.json')))
    .map((folder) => {
      const manifest = join(folder, 'qordia-module.json');
      /** @type {unknown} */
      const npm = JSON.parse(readFileSync(join(folder, 'package.json'), 'utf8'));
      const own = /** @type {{ version: string }} */ (npm).version;
      const text = replaced(manifest, MODULE.version, own);
      return { file: manifest, text: replaced(manifest, MODULE.engine, engine, text) };
    }),
].filter(({ file, text }) => readFileSync(file, 'utf8') !== text);

if (flag === '--check' && stale.length > 0) {
  const files = stale.map(({ file }) => file).join(', ');
  console.error(`${files} do not have the CLI's ${version} yet: run pnpm version-packages`);
  process.exit(1);
}
for (const { file, text } of stale) writeFileSync(file, text);
if (stale.some(({ file }) => file === CARGO)) {
  run('cargo', ['update', '--workspace', '--offline'], '.');
}
if (stale.some(({ file }) => file !== CARGO)) run('cargo', ['xtask', 'codegen'], '.');
console.log(`The runtime is ${version}`);

/**
 * The text of `file`, or `text`, with what `pattern` finds in it replaced by `value`.
 * @param {string} file
 * @param {RegExp} pattern
 * @param {string} value
 */
function replaced(file, pattern, value, text = readFileSync(file, 'utf8')) {
  if (!pattern.test(text)) throw new Error(`${file} has no ${String(pattern)}`);
  return text.replace(pattern, value);
}
