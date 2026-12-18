import { defineConfig } from 'vitest/config';

// Packages resolve to their source, so tests need no TypeScript build. The rest are Vite's
// defaults.
const conditions = ['@qordia/source', 'module', 'development|production'];

export default defineConfig({
  resolve: { conditions: [...conditions, 'browser'] },
  ssr: { resolve: { conditions: [...conditions, 'node'] } },
  test: {
    globalSetup: ['tools/build-wasm.ts'],
    include: ['{packages,modules,tools,examples,apps}/**/*.test.{ts,tsx,js}'],
    coverage: {
      // Every file of the SDK counts, tested or not. Providers need their databases, so
      // `pnpm test:storage` tests them.
      include: [
        'packages/{protocol,sdk-fdc3,platform,module,i18n,ui-kit,theme,react,testing,cli,node,storage-provider-kit,storage-server,storage-conformance}/src/**/*.{ts,tsx}',
      ],
      // A package's command only reads its arguments and calls what the tests cover. The storage
      // commands are run by `pnpm test:storage`, and most of the CLI's by `pnpm test:create`.
      exclude: [
        '**/generated/**',
        '**/*.{test,fixture}.*',
        'packages/*/src/{main,cli}.ts',
        'packages/cli/src/commands/**',
      ],
      reporter: ['text'],
      thresholds: { lines: 90, functions: 90, branches: 90, statements: 90 },
    },
  },
});
