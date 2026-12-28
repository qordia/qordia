import { copyFileSync } from 'node:fs';

import { defineConfig } from 'tsup';

/** One page with all that it needs, so that a desk installs this package and no other for it. */
export default defineConfig({
  entry: ['src/main.ts'],
  format: 'esm',
  platform: 'browser',
  target: 'es2023',
  splitting: true,
  minify: true,
  clean: true,
  noExternal: [/./],
  onSuccess: () => {
    copyFileSync('src/index.html', 'dist/index.html');
    return Promise.resolve();
  },
});
