import { execSync } from 'node:child_process';

/**
 * Vitest global setup: builds the WebAssembly the packages load, such as `@qordia/testing`'s
 * agent, so tests never run an old one. Cargo rebuilds only what changed.
 */
export default function buildWasm(): void {
  execSync('pnpm -r --if-present run build:wasm', { stdio: 'pipe' });
}
