// @vitest-environment happy-dom
import type { DesktopAgent } from '@finos/fdc3-standard';
import type { OwnCatalogs, Strings } from '@qordia/i18n';
import { type ModuleInfo, QordiaError, type ThemeState } from '@qordia/protocol';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { ModuleContext } from './context';
import { defineModule, runModule } from './define';
import { audit, fakePage } from './page.fixture';

const fdc3 = {} as DesktopAgent;

/** The page of `module`, or of an app: its connection, and the user signing out. */
function modulePage(module: ModuleInfo | null = audit) {
  const english = { chain: ['en'], strings: {} };
  const page = fakePage({
    current_module: module,
    get_theme: { backdrop: 'none' },
    get_strings: english,
  });
  const signOut = (): void => {
    page.hear({ type: 'session.changed', state: 'signedOut' });
  };
  return { ...page, signOut };
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe('runModule', () => {
  it('deactivates once, when the page goes away, the user signs out or the page is ended', async () => {
    const window = new EventTarget();
    vi.stubGlobal('addEventListener', window.addEventListener.bind(window));
    const deactivate = vi.fn();
    const page = modulePage();
    const end = await runModule({ activate: vi.fn(), deactivate }, page.connection, fdc3);

    end();
    window.dispatchEvent(new Event('pagehide'));
    page.signOut();
    expect(deactivate).toHaveBeenCalledOnce();
  });

  it('keeps a page the desk opened for a slot going as the user signs out', async () => {
    const deactivate = vi.fn();
    const page = modulePage({ ...audit, slot: 'sign-in' });
    const end = await runModule({ activate: vi.fn(), deactivate }, page.connection, fdc3);

    page.signOut();
    expect(deactivate).not.toHaveBeenCalled();
    end();
    expect(deactivate).toHaveBeenCalledOnce();
  });

  it("refuses an app's page", async () => {
    const activate = vi.fn();
    await expect(runModule({ activate }, modulePage(null).connection, fdc3)).rejects.toThrow(
      "this page is an app's, not a module's",
    );
    expect(activate).not.toHaveBeenCalled();
  });

  it('never deactivates a module that failed to activate', async () => {
    const deactivate = vi.fn();
    const page = modulePage();
    const activate = () => Promise.reject(new Error('no audit store'));
    await expect(runModule({ activate, deactivate }, page.connection, fdc3)).rejects.toThrow(
      'no audit store',
    );
    expect(page.watchers).toEqual([]);
  });

  it('logs a deactivate that throws', async () => {
    const failed = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const page = modulePage();
    const deactivate = (): void => {
      throw new Error('flush failed');
    };
    await runModule({ activate: vi.fn(), deactivate }, page.connection, fdc3);

    page.signOut();
    await vi.waitFor(() => {
      const what = 'Qordia: module acme.audit failed to deactivate';
      expect(failed).toHaveBeenCalledWith(what, new Error('flush failed'));
    });
  });
});

/** The strings a module whose own are `own` gets, from a desk that answers `get_strings` so. */
async function stringsGiven(
  getStrings: unknown,
  own: OwnCatalogs<string>,
): Promise<Strings | undefined> {
  let strings: Strings | undefined;
  const page = fakePage({ current_module: audit, get_strings: getStrings });
  const activate = (ctx: ModuleContext): void => {
    strings = ctx.strings;
  };
  await runModule({ activate, strings: own }, page.connection, fdc3);
  return strings;
}

describe("a module's strings", () => {
  it("are the desk's over the module's own", async () => {
    const given = { chain: ['fr-CA', 'fr', 'en'], strings: { fr: { pin: 'Épingler' } } };
    const strings = await stringsGiven(given, { en: { pin: 'Pin', unpin: 'Unpin' } });

    expect([strings?.text('pin'), strings?.text('unpin')]).toEqual(['Épingler', 'Unpin']);
  });

  it('are named as its English strings are', () => {
    const definition = defineModule({
      strings: { en: { pin: 'Pin' } },
      activate(ctx) {
        ctx.strings.text('pin');
        // @ts-expect-error: the module has no string of that name.
        ctx.strings.text('pni');
      },
    });

    expect(definition.strings?.en.pin).toBe('Pin');
  });

  it("are the module's own on a desk that gives none", async () => {
    const warned = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    const unknown = new QordiaError({ code: 'invalid_input', message: 'unknown command' });
    const strings = await stringsGiven(unknown, { en: { pin: 'Pin' } });

    expect([strings?.text('pin'), strings?.locale]).toEqual(['Pin', 'en']);
    expect(warned).toHaveBeenCalledOnce();
  });
});

describe('defineModule', () => {
  it("logs a module's failure, a refusal included", async () => {
    const failed = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    vi.stubGlobal('fdc3', fdc3);
    vi.stubGlobal('__QORDIA__', modulePage().connection);
    const message = 'module `acme.audit` needs the `workspaces.manage` permission';
    const denied = new QordiaError({ code: 'permission_denied', message });

    defineModule({ activate: () => Promise.reject(denied) });
    await vi.waitFor(() => {
      expect(failed).toHaveBeenCalledWith('Qordia: the module failed to start', denied);
    });
  });

  it("gives the page the module's title, language and direction before it activates", async () => {
    const strings = { chain: ['ar-EG', 'ar', 'en'], strings: { ar: { pin: 'تثبيت' } } };
    vi.stubGlobal('fdc3', fdc3);
    vi.stubGlobal(
      '__QORDIA__',
      fakePage({ current_module: audit, get_strings: strings }).connection,
    );
    const root = document.documentElement;
    const seen = new Promise<string[]>((resolve) => {
      defineModule({
        activate: () => {
          resolve([document.title, root.lang, root.dir]);
        },
      });
    });

    await expect(seen).resolves.toEqual([audit.title, 'ar', 'rtl']);
  });

  it("marks the page's root while the desk shows a backdrop behind module windows", async () => {
    const page = modulePage();
    vi.stubGlobal('fdc3', fdc3);
    vi.stubGlobal('__QORDIA__', page.connection);
    const root = document.documentElement;
    const look = (backdrop: ThemeState['backdrop']): void => {
      page.hear({ type: 'theme.changed', theme: { backdrop } as ThemeState });
    };

    defineModule({ activate: vi.fn() });
    await vi.waitFor(() => {
      expect(page.calls).toContainEqual(['get_theme', undefined]);
    });
    expect(root.hasAttribute('data-q-backdrop')).toBe(false);
    look('mica');
    expect(root.getAttribute('data-q-backdrop')).toBe('mica');
    look('none');
    expect(root.hasAttribute('data-q-backdrop')).toBe(false);
  });
});
