// @vitest-environment happy-dom
import { createStrings } from '@qordia/i18n';
import {
  type ModuleContext,
  type ModuleManifest,
  type ThemeState,
  defineModule,
} from '@qordia/module';
import { type DeskOptions, createDesk } from '@qordia/testing';
import { afterEach, describe, expect, it, vi } from 'vitest';

import manifest from '../qordia-module.json';
import page from './index';
import { header, tabs } from './page';
import { english } from './strings';

const desk: Parameters<typeof createDesk>[0] = {
  platform: { id: 'test', name: 'Test' },
  apps: [{ appId: 'chart', title: 'Chart', type: 'web', details: { url: 'chart/index.html' } }],
};
/** A module the page has no code for, with a setting of every kind and a command with a key. */
const toasts: ModuleManifest = {
  id: 'acme.toasts',
  version: '1.0.0',
  engine: '*',
  title: 'Toasts',
  main: 'index.js',
  contributes: {
    commands: [{ id: 'acme.toasts.clear', title: 'Clear toasts', hotkey: 'Ctrl+Alt+C' }],
    settings: {
      seconds: {
        type: 'integer',
        default: 5,
        minimum: 1,
        title: 'Seconds shown',
        description: 'How long a toast stays.',
      },
      sound: { type: 'boolean', default: true },
      lines: { type: 'integer', default: 2, enum: [1, 2, 3] },
      greeting: { type: 'string', default: 'Hello' },
    },
  },
};

afterEach(() => {
  vi.restoreAllMocks();
  document.body.replaceChildren();
  document.adoptedStyleSheets = [];
  Reflect.deleteProperty(globalThis, 'fdc3');
});

/**
 * The settings page on a desk with `acme.toasts`, where machine policy locks `locked`, listed, and
 * `given` the desk's strings and the system's locale.
 */
async function open(
  locked: string[] = [],
  given: Pick<DeskOptions, 'strings' | 'locale'> = {},
): Promise<ModuleContext> {
  let context: ModuleContext | undefined;
  const watched = defineModule({
    ...page,
    activate(ctx) {
      context = ctx;
      return page.activate(ctx);
    },
  });
  const idle = defineModule({ activate: () => undefined });
  const modules = [
    { manifest: manifest as ModuleManifest, definition: watched },
    { manifest: toasts, definition: idle },
  ];
  await createDesk(desk, { modules, locked, ...given });
  await vi.waitFor(() => {
    expect(keyRow('qordia.settings.show')).toBeDefined();
    expect(settingRow('acme.toasts.seconds')).toBeDefined();
  });
  if (!context) throw new Error('the settings page has not activated');
  return context;
}

/** The row of `id` in the panel `panel`: its control, where its value comes from, and more. */
function rowIn(panel: number, id: string) {
  const rows = document.querySelectorAll<HTMLElement>(
    `#q-settings-panel-${String(panel)} [data-id]`,
  );
  const shown = [...rows].find((each) => each.dataset['id'] === id);
  const control = shown?.querySelector<HTMLInputElement>('input, select');
  if (!shown || !control) return undefined;
  const text = (selector: string) => shown.querySelector(selector)?.textContent;
  const reset = shown.querySelector('button') ?? undefined;
  return { control, from: text('.q-settings-from'), problem: text('.q-settings-problem'), reset };
}

const settingRow = (id: string) => rowIn(0, id);
const keyRow = (id: string) => rowIn(1, id);
const setting = (id: string) => settingRow(id) ?? expect.fail(`no setting ${id}`);
const key = (id: string) => keyRow(id) ?? expect.fail(`no key for ${id}`);

/** Gives `control` the value `value`, as the user would. */
function change(control: HTMLInputElement, value: string): void {
  control.value = value;
  control.dispatchEvent(new Event('change'));
}

/** The user's value of each of `acme.toasts`' settings, as the desk has them. */
async function values(context: ModuleContext): Promise<unknown[]> {
  const listed = await context.deskSettings.list();
  return listed.filter(({ from }) => from === 'user').map(({ name, value }) => [name, value]);
}

describe('the settings page', () => {
  it('draws a control for each setting a module declares, with no code for it', async () => {
    await open();
    const headings = [...document.querySelectorAll('#q-settings-panel-0 h2')];
    expect(headings.map((heading) => heading.textContent)).toEqual(['Desk', 'Toasts']);
    const controls = ['greeting', 'lines', 'seconds', 'sound'].map((name) => {
      const { control } = setting(`acme.toasts.${name}`);
      return [control.type, control.type === 'checkbox' ? control.checked : control.value];
    });
    expect(controls).toEqual([
      ['text', 'Hello'],
      ['select-one', '1'],
      ['number', '5'],
      ['checkbox', true],
    ]);
    const seconds = setting('acme.toasts.seconds');
    expect([seconds.control.min, seconds.control.step, seconds.from]).toEqual([
      '1',
      '1',
      'Default',
    ]);
    expect(document.getElementById('q-setting-acme.toasts.seconds-about')?.textContent).toBe(
      'How long a toast stays.',
    );
  });

  it("gives the user's value of each kind, of the declared type, and takes it back", async () => {
    const context = await open();
    change(setting('acme.toasts.lines').control, '2');
    setting('acme.toasts.sound').control.click();
    change(setting('acme.toasts.greeting').control, 'Hi');
    change(setting('acme.toasts.seconds').control, '8');
    await vi.waitFor(async () => {
      await expect(values(context)).resolves.toEqual([
        ['greeting', 'Hi'],
        ['lines', 3],
        ['seconds', 8],
        ['sound', false],
      ]);
    });
    await vi.waitFor(() => {
      expect(setting('acme.toasts.seconds').from).toBe('Yours');
    });
    setting('acme.toasts.seconds').reset?.click();
    await vi.waitFor(() => {
      expect(setting('acme.toasts.seconds').from).toBe('Default');
    });
  });
});

describe("a module's settings", () => {
  it("show in the user's locale, as the desk's strings give their text", async () => {
    const fr = {
      'acme.toasts#title': 'Notifications',
      'acme.toasts.seconds#title': 'Secondes affichées',
      'acme.toasts.seconds#description': 'Combien de temps une notification reste.',
      'acme.toasts.lines=2': 'Deux lignes',
    };
    await open([], { locale: 'fr-CA', strings: { fr } });
    const headings = [...document.querySelectorAll('#q-settings-panel-0 h2')];
    expect(headings.map((heading) => heading.textContent)).toEqual(['Desk', 'Notifications']);
    const row = document.querySelector('[data-id="acme.toasts.seconds"]');
    expect(row?.querySelector('label')?.textContent).toBe('Secondes affichées');
    expect(document.getElementById('q-setting-acme.toasts.seconds-about')?.textContent).toBe(
      'Combien de temps une notification reste.',
    );
    const { options } = setting('acme.toasts.lines').control as unknown as HTMLSelectElement;
    expect([...options].map((option) => option.textContent)).toEqual(['1', 'Deux lignes', '3']);
  });
});

describe('its rows', () => {
  it('say what a setting does not allow, until the user sets what it does', async () => {
    await open();
    change(setting('acme.toasts.seconds').control, '8');
    await vi.waitFor(() => {
      expect(setting('acme.toasts.seconds').from).toBe('Yours');
    });
    change(setting('acme.toasts.seconds').control, '');
    expect(setting('acme.toasts.seconds').problem).toBe('Enter a number.');
    change(setting('acme.toasts.seconds').control, '0');
    await vi.waitFor(() => {
      expect(setting('acme.toasts.seconds').problem).toBe('The value is below the minimum of 1');
    });
    expect(setting('acme.toasts.seconds').control.getAttribute('aria-invalid')).toBe('true');
    change(setting('acme.toasts.seconds').control, '8');
    await vi.waitFor(() => {
      expect(setting('acme.toasts.seconds').problem).toBe('');
    });
  });

  it('show what machine policy locks as locked, with no way to change it', async () => {
    await open(['acme.toasts.seconds', 'acme.toasts.clear']);
    for (const { control, from } of [setting('acme.toasts.seconds'), key('acme.toasts.clear')]) {
      expect([control.disabled, from]).toEqual([true, 'Locked by your organisation']);
    }
    expect(setting('acme.toasts.sound').control.disabled).toBe(false);
  });
});

describe('its keys', () => {
  it("give the user's key as they type it, and refuse another command's", async () => {
    await open();
    const headings = [...document.querySelectorAll('#q-settings-panel-1 h2')];
    expect(headings.map((heading) => heading.textContent)).toEqual(['Settings', 'Toasts']);
    expect(key('acme.toasts.clear').control.value).toBe('Ctrl+Alt+C');

    change(key('qordia.settings.show').control, 'ctrl+shift+k');
    await vi.waitFor(() => {
      expect(key('qordia.settings.show').control.value).toBe('Ctrl+Shift+K');
    });
    expect(key('qordia.settings.show').from).toBe('Yours');
    change(key('qordia.settings.show').control, 'ctrl+alt+c');
    await vi.waitFor(() => {
      expect(key('qordia.settings.show').problem).toBe(
        'ctrl+alt+c already runs “Clear toasts”. Give that command another key first.',
      );
    });
    change(key('qordia.settings.show').control, ' ');
    expect(key('qordia.settings.show').control.value).toBe('Ctrl+Shift+K');
    expect(key('qordia.settings.show').problem).toBe('Type a key, such as Ctrl+Shift+K.');
    key('qordia.settings.show').reset?.click();
    await vi.waitFor(() => {
      expect(key('qordia.settings.show').control.value).toBe('');
    });
  });

  it('are under a tab of their own, which the arrow keys reach', async () => {
    await open();
    const [settings, keys] = document.querySelectorAll<HTMLElement>('[role="tab"]');
    keys?.click();
    const panel = (index: number) => document.getElementById(`q-settings-panel-${String(index)}`);
    expect([keys?.getAttribute('aria-selected'), panel(0)?.hidden, panel(1)?.hidden]).toEqual([
      'true',
      true,
      false,
    ]);
    keys?.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
    expect([settings?.getAttribute('aria-selected'), document.activeElement]).toEqual([
      'true',
      settings,
    ]);
    expect(panel(0)?.getAttribute('aria-labelledby')).toBe(settings?.id);
  });

  it('go to the next tab with the left arrow in a right-to-left locale', () => {
    const panels = ['A', 'B', 'C'].map((title) => [title, document.createElement('div')] as const);
    const list = tabs(panels, 'rtl')[0] ?? expect.fail('no tabs');
    document.body.append(list);
    const press = (key: string) => {
      list.dispatchEvent(new KeyboardEvent('keydown', { key }));
      return list.querySelector('[aria-selected="true"]')?.textContent;
    };
    expect([press('ArrowLeft'), press('ArrowLeft'), press('ArrowRight')]).toEqual(['B', 'C', 'B']);
  });
});

describe('its tray command', () => {
  it('shows the page with every setting and key as it is now', async () => {
    const context = await open();
    const shown = vi.spyOn(context.window, 'show');
    const listed = vi.spyOn(context.deskSettings, 'list');
    await context.deskSettings.setShortcut('acme.toasts.clear', 'Alt+X');
    await context.commands.execute('qordia.settings.show');
    await vi.waitFor(() => {
      expect(key('acme.toasts.clear').control.value).toBe('Alt+X');
    });
    expect(listed).toHaveBeenCalled();
    expect(shown).toHaveBeenCalledWith({ focus: true });
  });
});

describe('its header', () => {
  it("shows the theme's logo, named for the product", () => {
    const { element, show } = header(createStrings(['en'], {}, { en: english }));
    const theme = { id: 'acme.brand', name: 'Acme', productName: 'Acme Desk' };
    show({ theme: { ...theme, logo: 'theme:assets/logo.svg' } } as ThemeState);
    const logo = element.querySelector('img');
    expect([logo?.hidden, logo?.getAttribute('src'), logo?.alt]).toEqual([
      false,
      'theme:assets/logo.svg',
      'Acme Desk',
    ]);
    show({ theme } as ThemeState);
    expect(logo?.hidden).toBe(true);
  });
});
