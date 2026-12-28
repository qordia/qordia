// The pages of `pnpm test:accessibility` that show the copilot, from its source, on a test desk.
import { cpSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { build } from 'esbuild';

const SCENES = ['start', 'waiting', 'answered', 'refused', 'failed', 'chats'];

/**
 * Writes the pages into `folder`, for a web server, in the look that `theme` has for each mode. Answers
 * the path and the title of each.
 * @param {string} folder
 * @param {string} theme
 */
export async function copilotPages(folder, theme) {
  await build({
    entryPoints: { copilot: 'packages/copilot/src/scenes.fixture.ts' },
    outdir: join(folder, 'js'),
    bundle: true,
    splitting: true,
    format: 'esm',
    platform: 'browser',
    target: 'es2023',
    conditions: ['@qordia/source'],
    external: ['node:*'],
  });
  // The script loads the desk from here.
  mkdirSync(join(folder, 'wasm'));
  cpSync('packages/testing/wasm/agent_bg.wasm', join(folder, 'wasm/agent_bg.wasm'));
  writeFileSync(join(folder, 'theme.json'), theme);
  // The page's own rules, but for the test desk, which is WebAssembly.
  const page = readFileSync('packages/copilot/src/index.html', 'utf8')
    .replace("script-src 'self'", "script-src 'self' 'wasm-unsafe-eval'")
    .replace('connect-src', "connect-src 'self'")
    .replace('main.js', 'js/copilot.js');
  writeFileSync(join(folder, 'copilot.html'), page);
  /** @type {unknown} */
  const modes = JSON.parse(theme);
  return Object.keys(/** @type {object} */ (modes)).flatMap((mode) =>
    SCENES.map((scene) => ({
      path: `copilot.html?scene=${scene}&mode=${mode}`,
      title: `Copilot, ${scene}, ${mode}`,
    })),
  );
}
