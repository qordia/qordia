import { defineConfig } from 'vite';

// The runtime runs dist/index.js, with everything it imports in it.
export default defineConfig({
  build: { lib: { entry: 'src/index.js', formats: ['es'], fileName: () => 'index.js' } },
});
