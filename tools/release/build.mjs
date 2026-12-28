// Builds the runtime, for the tests and for a release, copies what it built, and names the version
// of a release.
import { execFileSync } from 'node:child_process';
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
 * `configs` are files of settings for `tauri build`, over those in `tauri.conf.json`.
 * @param {Build} [build]
 * @param {string[]} [configs]
 */
export function buildRuntime(build = DEBUG, configs = []) {
  if (build.targets.length > 0) run('rustup', ['target', 'add', ...build.targets], '.');
  const bundle = MAC ? ['--bundles', 'app'] : ['--no-bundle'];
  const args = [...build.args, ...bundle, ...configs.flatMap((file) => ['--config', file])];
  run('pnpm', ['--filter', '@qordia/shell', 'tauri', 'build', ...args], '.');
}

/** Where the fourth part of a launcher's file version starts for each kind of pre-release. */
const RELEASE_VERSION = /^(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc)\.(\d{1,4}))?$/;
/** The most each part of a release's version may be, as a file version and an MSI's hold them. */
const MOST = [255, 255, 65_535, 65_535];
const PRERELEASES = new Map([
  ['alpha', 10_000],
  ['beta', 20_000],
  ['rc', 30_000],
]);

/**
 * The parts of the release `version`, in the order releases go: major, minor, patch, then where it
 * is among the pre-releases of that version, as `0.1.0-rc.1` is 30001 and `0.1.0` is 65535. Each
 * fits a Windows file version and an MSI's version.
 * @param {string} version
 * @returns {[number, number, number, number]}
 */
export function releaseParts(version) {
  const [, major, minor, patch, kind, n] = RELEASE_VERSION.exec(version) ?? [];
  const build = kind === undefined ? 65_535 : (PRERELEASES.get(kind) ?? 0) + Number(n);
  const parts = [major, minor, patch].map(Number).concat(build);
  if (major === undefined || parts.some((part, at) => part > (MOST[at] ?? 0))) {
    throw new Error(
      `${version} is no release: x.y.z, with x and y at most 255 and z at most 65535, or a ` +
        'pre-release of it as -alpha.N, -beta.N or -rc.N',
    );
  }
  return /** @type {[number, number, number, number]} */ (parts);
}

/**
 * Builds the launcher of the release `version` for Windows, where MSIs install it, and returns its
 * path. Its file version is the version's {@link releaseParts}, so that the MSI of a newer version
 * replaces the launcher that every version's MSI shares.
 * @param {string} version
 */
export function buildLauncher(version) {
  // tauri-build sets the file version from the version in its config, with the build metadata last.
  const TAURI_CONFIG = JSON.stringify({
    version: `${version}+${String(releaseParts(version)[3])}`,
  });
  execFileSync('cargo', ['build', '--release', ...LAUNCHER_BUILD], {
    stdio: 'inherit',
    env: { ...process.env, TAURI_CONFIG },
  });
  return join(TARGET, 'release', 'qordia-launcher.exe');
}

/**
 * What builds the launcher, with Tauri's features as `tauri build` gives the runtime, so that the two
 * share the builds of their dependencies.
 */
export const LAUNCHER_BUILD = ['-p', 'qordia-launcher', '--features', 'tauri/custom-protocol'];

/**
 * The path of the runtime's program in its folder, on the system `os`, as `process.platform` names
 * it: on macOS in its app.
 * @param {string} os
 */
export function runtimeProgram(os) {
  if (os === 'darwin') return 'Qordia.app/Contents/MacOS/qordia-shell';
  return os === 'win32' ? 'qordia-shell.exe' : 'qordia-shell';
}

/**
 * Copies the runtime of `build` into the folder `files`, and returns the path of its program there:
 * on Windows and Linux the program, with its modules and a release's licences beside it, on macOS
 * its app.
 * @param {Build} build
 * @param {string} files
 */
export function copyRuntime(build, files) {
  if (MAC) {
    const app = join(build.folder, 'bundle', 'macos', 'Qordia.app');
    cpSync(app, join(files, 'Qordia.app'), { recursive: true });
    return runtimeProgram(process.platform);
  }
  const program = runtimeProgram(process.platform);
  cpSync(join(build.folder, program), join(files, program));
  for (const folder of build === RELEASE ? ['modules', 'licenses'] : ['modules']) {
    cpSync(join(build.folder, folder), join(files, folder), { recursive: true });
  }
  chmodSync(join(files, program), 0o755);
  return program;
}

/**
 * The version of a release: the CLI's, which Changesets keeps the runtime's too (ADR 0021), once
 * its form is one a release can have, which CI checks.
 */
export function releaseVersion() {
  /** @type {unknown} */
  const cli = JSON.parse(readFileSync('packages/cli/package.json', 'utf8'));
  const { version } = /** @type {{ version: string }} */ (cli);
  releaseParts(version);
  return version;
}
