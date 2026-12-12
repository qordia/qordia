import { type ModuleContext, type ModuleManifest, defineModule } from '@qordia/module';
import { describe, expect, it, vi } from 'vitest';

import { createDesk } from './index';
import { manifest } from './manifest.fixture';

const page: ModuleManifest = {
  id: 'acme.settings',
  version: '1.0.0',
  engine: '*',
  title: 'Settings',
  main: 'index.js',
  permissions: ['settings.manage'],
};

describe('strings', () => {
  it("a module shows the desk's strings in the system's locale, then in the one picked", async () => {
    const titles: string[] = [];
    let settings: ModuleContext | undefined;
    const definition = defineModule({
      strings: { en: { title: 'Settings' } },
      activate(ctx) {
        titles.push(ctx.strings.text('title'));
        settings = ctx;
      },
    });
    const strings = {
      fr: { 'acme.settings.title': 'Réglages' },
      de: { 'acme.settings.title': 'Einstellungen' },
    };
    await createDesk(manifest, {
      modules: [{ manifest: page, definition }],
      strings,
      locale: 'fr-CA',
    });
    expect(titles).toEqual(['Réglages']);

    await settings?.deskSettings.set('qordia.desk.locale', 'de');
    await vi.waitFor(() => {
      expect(titles).toEqual(['Réglages', 'Einstellungen']);
    });
    await settings?.deskSettings.set('qordia.desk.locale', 'en');
    await vi.waitFor(() => {
      expect(titles.at(-1)).toBe('Settings');
    });
  });

  it('refuses strings a desk would leave out', async () => {
    const strings = { fr: { title: 'Réglages' } };
    await expect(createDesk(manifest, { strings })).rejects.toThrow('`strings`: ');
  });
});

describe('a module page loaded again', () => {
  it('ends before it starts again, one still starting included', async () => {
    const shown: string[] = [];
    let first = true;
    const setter = defineModule({
      async activate(ctx) {
        if (first) {
          first = false;
          await ctx.deskSettings.set('qordia.desk.locale', 'de');
        }
      },
    });
    const toasts = defineModule({
      strings: { en: { title: 'Toasts' } },
      activate(ctx) {
        shown.push(ctx.strings.text('title'));
      },
      deactivate() {
        shown.push('ended');
      },
    });
    const modules = [
      { manifest: page, definition: setter },
      { manifest: { ...page, id: 'acme.toasts', permissions: [] }, definition: toasts },
    ];
    await createDesk(manifest, {
      modules,
      strings: { de: { 'acme.toasts.title': 'Mitteilungen' } },
    });

    await vi.waitFor(() => {
      // The first page may ask for its strings before the locale changes or after.
      expect(shown.slice(1)).toEqual(['ended', 'Mitteilungen']);
    });
  });
});
