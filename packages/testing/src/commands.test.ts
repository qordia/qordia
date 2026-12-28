import { type ModuleContext, type ModuleManifest, defineModule } from '@qordia/module';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { createDesk } from './index';
import { manifest } from './manifest.fixture';

const audit: ModuleManifest = {
  id: 'acme.audit',
  version: '1.0.0',
  engine: '*',
  title: 'Audit log',
  main: 'index.js',
  contributes: {
    commands: [{ id: 'acme.audit.show', title: 'Show audit log' }],
    dockItems: [{ id: 'acme.audit.dock', title: 'Audit', command: 'acme.audit.show' }],
  },
};
const dock: ModuleManifest = {
  id: 'acme.dock',
  version: '1.0.0',
  engine: '*',
  title: 'Dock',
  main: 'index.js',
};

afterEach(() => {
  Reflect.deleteProperty(globalThis, 'fdc3');
});

describe('commands', () => {
  it('run in the module that handles them, from a dock in another module', async () => {
    let shown = 0;
    let docked: ModuleContext | undefined;
    const handling = defineModule({
      async activate(ctx) {
        await ctx.commands.handle('acme.audit.show', () => {
          shown += 1;
        });
      },
    });
    const docking = defineModule({
      activate(ctx) {
        docked = ctx;
      },
    });
    await createDesk(manifest, {
      modules: [
        { manifest: audit, definition: handling },
        { manifest: dock, definition: docking },
      ],
    });
    const ctx = await vi.waitFor(() => {
      expect(docked).toBeDefined();
      return docked as ModuleContext;
    });

    const item = { id: 'acme.audit.dock', title: 'Audit', command: 'acme.audit.show' };
    await expect(ctx.dock.items()).resolves.toEqual([{ ...item, module: 'acme.audit' }]);
    await ctx.commands.execute('acme.audit.show');
    await vi.waitFor(() => {
      expect(shown).toBe(1);
    });
    const missing = ctx.commands.execute('acme.audit.hide');
    await expect(missing).rejects.toMatchObject({ code: 'not_found' });
  });

  it('are handled only by their own module', async () => {
    let handled: Promise<unknown> | undefined;
    const docking = defineModule({
      activate(ctx) {
        handled = ctx.commands.handle('acme.audit.show', () => undefined);
      },
    });
    const idle = defineModule({ activate: () => Promise.resolve() });
    await createDesk(manifest, {
      modules: [
        { manifest: audit, definition: idle },
        { manifest: dock, definition: docking },
      ],
    });
    await vi.waitFor(() => {
      expect(handled).toBeDefined();
    });

    await expect(handled).rejects.toMatchObject({
      code: 'permission_denied',
      message: "`acme.audit.show` is module `acme.audit`'s command, and only it handles it",
    });
  });
});

describe("the desk's categories", () => {
  it('reach a module that may launch apps, as the desk names and orders them', async () => {
    let listed: Promise<unknown> | undefined;
    const docking = defineModule({
      activate(ctx) {
        listed = ctx.dock.categories();
      },
    });
    const [blotter, chart] = manifest.apps;
    if (!blotter || !chart) throw new Error('the desk has two apps');
    const desk = {
      ...manifest,
      apps: [
        { ...blotter, categories: ['orders'] },
        { ...chart, categories: ['charts', 'orders'] },
      ],
      categories: [{ name: 'Charts', title: 'Charting' }],
    };
    const launching = { ...dock, permissions: ['apps.launch' as const] };
    await createDesk(desk, { modules: [{ manifest: launching, definition: docking }] });
    await vi.waitFor(() => {
      expect(listed).toBeDefined();
    });

    await expect(listed).resolves.toEqual([
      { title: 'Charting', apps: ['chart'] },
      { title: 'Orders', apps: ['blotter', 'chart'] },
    ]);
  });
});
