// `node tools/release/version.mjs`: after `changeset version`, gives the Rust workspace the CLI's
// version, which is the runtime's (docs/adr/0021-releases-and-updates.md): in Cargo.toml, which the
// runtime's Tauri config takes it from, and in Cargo.lock. Either fails for a version no release
// can have, such as a pre-release other than -alpha.N, -beta.N or -rc.N.
// `node tools/release/version.mjs --check`: fails unless Cargo.toml already has it, as CI checks.
import { readFileSync, writeFileSync } from 'node:fs';

import { run } from '../runtime/programs.mjs';
import { releaseVersion } from './build.mjs';

const CARGO = 'Cargo.toml';
/** The workspace's own version, which every crate of ours takes. */
const WORKSPACE = /(?<=\[workspace\.package\]\nversion = ")[^"]+/;

const [flag, ...rest] = process.argv.slice(2);
if (rest.length > 0 || (flag !== undefined && flag !== '--check')) {
  console.error('Usage: node tools/release/version.mjs [--check]');
  process.exit(2);
}

const version = releaseVersion();
const cargo = readFileSync(CARGO, 'utf8');
const workspace = WORKSPACE.exec(cargo)?.[0];
if (workspace === undefined) throw new Error(`${CARGO} names no version in [workspace.package]`);
if (workspace === version) {
  console.log(`The runtime is ${version}`);
} else if (flag === '--check') {
  console.error(`${CARGO} is ${workspace}, not the CLI's ${version}: run pnpm version-packages`);
  process.exit(1);
} else {
  writeFileSync(CARGO, cargo.replace(WORKSPACE, version));
  run('cargo', ['update', '--workspace', '--offline'], '.');
  console.log(`The runtime is ${version}`);
}
