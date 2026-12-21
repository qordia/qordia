// `node tools/release/sboms.mjs <out>`: writes into `<out>` the CycloneDX SBOMs of a release: of
// our npm packages, of each platform's runtime and of each Windows launcher, of the crates built
// for its target. With build dependencies, as some build C code into the program, such as
// OpenSSL's and SQLCipher's. It needs pnpm and cargo-cyclonedx.
import { execFileSync } from 'node:child_process';
import { mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { run } from '../runtime/programs.mjs';

/**
 * Each platform the runtime is released for: the Rust target of its crates, which the universal
 * runtime's two share, and on Windows the architecture of its MSIs, which hold its launcher.
 * @type {Readonly<Record<string, { target: string, msi?: string }>>}
 */
export const PLATFORMS = {
  'win32-x64': { target: 'x86_64-pc-windows-msvc', msi: 'x64' },
  'win32-arm64': { target: 'aarch64-pc-windows-msvc', msi: 'arm64' },
  'darwin-universal': { target: 'aarch64-apple-darwin' },
  'linux-x64': { target: 'x86_64-unknown-linux-gnu' },
};

/** The SBOM of our npm packages. */
export const NPM_SBOM = 'npm.cdx.json';

/**
 * The SBOM of the runtime of `platform`.
 * @param {string} platform
 */
export const runtimeSbom = (platform) => `qordia-runtime-${platform}.cdx.json`;

/**
 * The SBOM of the Windows launcher for `arch`.
 * @param {string} arch
 */
export const launcherSbom = (arch) => `qordia-launcher-win32-${arch}.cdx.json`;

/**
 * Writes into `out` the SBOM `name` of the crate in `folder` for `target`. cargo-cyclonedx writes
 * it beside every crate of the workspace, and only the crate's is kept.
 * @param {string} out
 * @param {string} folder
 * @param {string} target
 * @param {string} name
 */
function crateSbom(out, folder, target, name) {
  const stem = name.replace(/\.json$/, '');
  const args = ['cyclonedx', '--format', 'json', '--spec-version', '1.5'];
  const scope = ['--manifest-path', join(folder, 'Cargo.toml'), '--target', target];
  run('cargo', [...args, ...scope, '--override-filename', stem], '.');
  renameSync(join(folder, name), join(out, name));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const [folder, ...rest] = process.argv.slice(2);
  if (folder === undefined || rest.length > 0) {
    console.error('Usage: node tools/release/sboms.mjs <out>');
    process.exit(2);
  }
  const out = resolve(folder);
  mkdirSync(out, { recursive: true });
  const npm = execFileSync('pnpm', ['sbom', '--sbom-format', 'cyclonedx', '--prod'], {
    maxBuffer: 64 * 1024 * 1024,
    shell: process.platform === 'win32',
  });
  writeFileSync(join(out, NPM_SBOM), npm);
  for (const [platform, { target, msi }] of Object.entries(PLATFORMS)) {
    crateSbom(out, 'apps/shell/src-tauri', target, runtimeSbom(platform));
    if (msi !== undefined) crateSbom(out, 'apps/launcher', target, launcherSbom(msi));
  }
}
