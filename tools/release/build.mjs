// Builds the runtime, for the tests and for a release, copies what it built, and names the version
// of a release.
import { chmodSync, cpSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

import { run } from '../runtime/programs.mjs';

/** Where cargo builds. */
export const TARGET = process.env['CARGO_TARGET_DIR'] ?? 'target';

const MAC = process.platform === 'darwin';
const MACS = 'universal-apple-darwin';

/**
 * A kind of build: its `tauri build` arguments, the Rust targets those need, and the folder it
 * lands in.
 * @typedef {{ args: string[], targets: string[], folder: string }} Build
 */

/** @type {Build} What CI's tests run. */
export const DEBUG = { args: ['--debug'], targets: [], folder: join(TARGET, 'debug') };

/** @type {Build} What a release ships: optimised, and on macOS one program for both kinds of Mac. */
export const RELEASE = MAC
  ? {
      args: ['--target', MACS],
      targets: ['aarch64-apple-darwin', 'x86_64-apple-darwin'],
      folder: join(TARGET, MACS, 'release'),
    }
  : { args: [], targets: [], folder: join(TARGET, 'release') };

/**
 * Builds the runtime as `build` says: on macOS as an app, which is where it finds its own modules.
 * @param {Build} [build]
 */
export function buildRuntime(build = DEBUG) {
  if (build.targets.length > 0) run('rustup', ['target', 'add', ...build.targets], '.');
  const bundle = MAC ? ['--bundles', 'app'] : ['--no-bundle'];
  run('pnpm', ['--filter', '@qordia/shell', 'tauri', 'build', ...build.args, ...bundle], '.');
}

/**
 * Copies the runtime of `build` into the folder `files`, and returns the path of its program there:
 * on Windows and Linux the program and its modules beside it, on macOS its app.
 * @param {Build} build
 * @param {string} files
 */
export function copyRuntime(build, files) {
  if (MAC) {
    const app = join(build.folder, 'bundle', 'macos', 'Qordia.app');
    cpSync(app, join(files, 'Qordia.app'), { recursive: true });
    return 'Qordia.app/Contents/MacOS/qordia-shell';
  }
  const program = process.platform === 'win32' ? 'qordia-shell.exe' : 'qordia-shell';
  cpSync(join(build.folder, program), join(files, program));
  cpSync(join(build.folder, 'modules'), join(files, 'modules'), { recursive: true });
  chmodSync(join(files, program), 0o755);
  return program;
}

/** The version of a release: the CLI's, which Changesets keeps the runtime's too (ADR 0021). */
export function releaseVersion() {
  /** @type {unknown} */
  const cli = JSON.parse(readFileSync('packages/cli/package.json', 'utf8'));
  return /** @type {{ version: string }} */ (cli).version;
}
