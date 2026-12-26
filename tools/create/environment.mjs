// The computer that `run.mjs` stands for: one with Node.js and no Rust.
import { ok } from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { delimiter, join } from 'node:path';

import { WINDOWS } from './terminal.mjs';

/**
 * The environment of a computer that has only Node.js: no folder with cargo on the PATH, npm's cache
 * and the runtime's in the folder `work`, and npm's registry at `registry`.
 * @param {string} work
 * @param {string} registry
 */
export function cleanEnvironment(work, registry) {
  const pathName = Object.keys(process.env).find((name) => name.toLowerCase() === 'path') ?? 'PATH';
  const folders = (process.env[pathName] ?? '').split(delimiter);
  const rust = (/** @type {string} */ folder) =>
    folder !== '' && ['cargo', 'rustc'].some((tool) => existsSync(join(folder, program(tool))));
  return {
    ...process.env,
    [pathName]: folders.filter((folder) => !rust(folder)).join(delimiter),
    npm_config_registry: registry,
    npm_config_cache: join(work, 'npm-cache'),
    npm_config_audit: 'false',
    npm_config_fund: 'false',
    npm_config_update_notifier: 'false',
    QORDIA_CACHE_DIR: join(work, 'qordia-cache'),
    QORDIA_RUNTIME_MIRROR: '',
    QORDIA_LOG: 'info',
  };
}

/** @param {string} name */
function program(name) {
  return WINDOWS ? `${name}.exe` : name;
}

/** @param {NodeJS.ProcessEnv} env */
export function noRust(env) {
  const cargo = spawnSync('cargo', ['--version'], { env, stdio: 'ignore' });
  const error = /** @type {NodeJS.ErrnoException | undefined} */ (cargo.error);
  ok(error?.code === 'ENOENT', 'cargo is still on the PATH');
  console.log('1. cargo is not on the PATH.');
}
