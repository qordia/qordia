import { execSync } from 'node:child_process';

/**
 * Vitest global setup: builds what the packages read as they run, so tests never read an old one:
 * the WebAssembly they load, such as `@qordia/testing`'s agent, which Cargo rebuilds only where it
 * changed, and the CLI's copies of the templates, docs and schemas.
 */
export default function setup(): void {
  execSync('pnpm -r --if-present run build:wasm', { stdio: 'pipe' });
  execSync('node scripts/copy.mjs', { cwd: 'packages/cli', stdio: 'pipe' });
}
