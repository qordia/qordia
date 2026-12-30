import { configDefaults, defineConfig } from 'vitest/config';

// Packages resolve to their source, so tests need no TypeScript build. The rest are Vite's
// defaults, but for `module` in Node.js: Node.js itself loads the dependencies, and a package's
// `module` build may be for bundlers only, as `@opentelemetry/api`'s is.
const conditions = ['@qordia/source', 'development|production'];

export default defineConfig({
  resolve: { conditions: [...conditions, 'module', 'browser'] },
  ssr: { resolve: { conditions: [...conditions, 'node'] } },
  test: {
    globalSetup: ['tools/test-setup.ts'],
    include: ['{packages,modules,tools,examples,apps}/**/*.test.{ts,tsx,js}'],
    // The CLI's copy of the templates, whose tests run in a desk: see `pnpm test:create`.
    exclude: [...configDefaults.exclude, 'packages/cli/templates/**'],
    coverage: {
      // Every file of the SDK counts, tested or not. Providers need their databases, so
      // `pnpm test:storage` tests them.
      include: [
        'packages/{protocol,sdk-fdc3,strip,platform,module,i18n,ui-kit,theme,react,testing,cli,node,agent,copilot,mcp-server,storage-provider-kit,storage-server,storage-conformance}/src/**/*.{ts,tsx}',
      ],
      // A package's command only reads its arguments and calls what the tests cover. The storage
      // commands are run by `pnpm test:storage`, and most of the CLI's by `pnpm test:create`.
      exclude: [
        '**/generated/**',
        '**/*.{test,fixture}.*',
        'packages/*/src/{main,cli}.ts',
        'packages/strip/src/page.ts',
        'packages/cli/src/commands/**',
      ],
      // The second is for Codecov (.github/workflows/ci.yml).
      reporter: ['text', 'lcovonly'],
      thresholds: { lines: 90, functions: 90, branches: 90, statements: 90 },
    },
  },
});
