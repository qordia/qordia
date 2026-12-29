import { type ModuleContext, type ModuleManifest, defineModule } from '@qordia/module';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { type DeskOptions, createDesk } from './index';
import { manifest } from './manifest.fixture';

const toasts: ModuleManifest = {
  id: 'acme.toasts',
  version: '1.0.0',
  engine: '*',
  title: 'Toasts',
  main: 'index.js',
  contributes: {
    settings: { seconds: { type: 'integer', default: 5, minimum: 1 } },
  },
};
const page: ModuleManifest = {
  id: 'acme.settings',
  version: '1.0.0',
  engine: '*',
  title: 'Settings',
  main: 'index.js',
  permissions: ['settings.manage'],
  contributes: {
    commands: [
      { id: 'acme.settings.show', title: 'Show settings', hotkey: 'Ctrl+Shift+S' },
      { id: 'acme.settings.reset', title: 'Reset settings' },
    ],
  },
};

afterEach(() => {
  Reflect.deleteProperty(globalThis, 'fdc3');
});

/** The context `module` activates with, on a desk with `others`, which do nothing, too. */
async function contextOf(
  module: ModuleManifest,
  others: ModuleManifest[] = [],
  options: DeskOptions = {},
): Promise<ModuleContext> {
  let context: ModuleContext | undefined;
  const definition = defineModule({
    activate(ctx) {
      context = ctx;
    },
  });
  const idle = defineModule({ activate: () => undefined });
  const modules = [
    { manifest: module, definition },
    ...others.map((other) => ({ manifest: other, definition: idle })),
  ];
  await createDesk(manifest, { ...options, modules });
  // The desk is made once every module has activated.
  if (!context) throw new Error('the module has not activated');
  return context;
}

describe('settings', () => {
  it("have the user's value, else their default, and the module hears each change", async () => {
    const { settings } = await contextOf(toasts);
    const heard: unknown[] = [];
    await settings.onChange('seconds', (value) => heard.push(value));

    await expect(settings.get('seconds')).resolves.toBe(5);
    await settings.set('seconds', 8);
    await expect(settings.get('seconds')).resolves.toBe(8);
    await settings.set('seconds', null);
    await vi.waitFor(() => {
      expect(heard).toEqual([8, 5]);
    });
    await expect(settings.set('seconds', 0)).rejects.toMatchObject({ code: 'invalid_input' });
    await expect(settings.get('missing')).rejects.toMatchObject({
      code: 'not_found',
      message: 'module `acme.toasts` declares no setting `missing`',
    });
  });
});

describe('desk settings', () => {
  it("list every module's settings, and give the user's own or take it back", async () => {
    const { deskSettings } = await contextOf(page, [toasts]);
    const heard: unknown[] = [];
    await deskSettings.onChange(({ id, value, from }) => heard.push([id, value, from]));
    const listed = await deskSettings.list();
    expect(listed.map(({ id, value, from }) => [id, value, from])).toEqual([
      ['qordia.desk.channelBorder', false, 'default'],
      ['qordia.desk.channelIcon', true, 'default'],
      ['qordia.desk.channelName', false, 'default'],
      ['qordia.desk.locale', 'system', 'default'],
      ['qordia.desk.snapDistance', 12, 'default'],
      ['qordia.desk.snapWindows', true, 'default'],
      ['qordia.desk.tabs', true, 'default'],
      ['qordia.desk.themeMode', 'system', 'default'],
      ['acme.toasts.seconds', 5, 'default'],
    ]);
    expect(listed.at(-1)?.module).toEqual({ id: 'acme.toasts', title: 'Toasts' });

    await deskSettings.set('acme.toasts.seconds', 8);
    await deskSettings.set('acme.toasts.seconds', null);
    await vi.waitFor(() => {
      expect(heard).toEqual([
        ['acme.toasts.seconds', 8, 'user'],
        ['acme.toasts.seconds', 5, 'default'],
      ]);
    });
    const seconds = (value: number) => deskSettings.set('acme.toasts.seconds', value);
    await expect(seconds(0)).rejects.toMatchObject({ code: 'invalid_input' });
    await expect(deskSettings.set('acme.toasts.colour', 'red')).rejects.toMatchObject({
      code: 'not_found',
    });
  });

  it('show what machine policy locks as locked, and do not change it', async () => {
    const policy = ['acme.toasts.seconds', 'acme.settings.*'];
    const { deskSettings } = await contextOf(page, [toasts], { locked: policy });
    const locks = async () => (await deskSettings.list()).map(({ id, locked }) => [id, locked]);
    const unlocked = [
      ['qordia.desk.channelBorder', false],
      ['qordia.desk.channelIcon', false],
      ['qordia.desk.channelName', false],
      ['qordia.desk.locale', false],
      ['qordia.desk.snapDistance', false],
      ['qordia.desk.snapWindows', false],
      ['qordia.desk.tabs', false],
      ['qordia.desk.themeMode', false],
    ];
    await expect(locks()).resolves.toEqual([...unlocked, ['acme.toasts.seconds', true]]);
    const refused = { code: 'permission_denied', details: { lockedBy: 'policy' } };
    await expect(deskSettings.set('acme.toasts.seconds', 8)).rejects.toMatchObject(refused);
    const seconds = (await deskSettings.list()).at(-1);
    expect(seconds?.value).toBe(5);
    const keys = await deskSettings.shortcuts();
    expect(keys.map(({ locked }) => locked)).toEqual([true, true]);
    await expect(deskSettings.setShortcut('acme.settings.show', 'Alt+S')).rejects.toMatchObject(
      refused,
    );
  });
});

describe('desk shortcuts', () => {
  it("list every command's key, and give the user's own or take it back", async () => {
    const { deskSettings } = await contextOf(page, [toasts]);
    const heard: unknown[] = [];
    await deskSettings.onChange((setting) => heard.push(setting));
    const keys = async () =>
      (await deskSettings.shortcuts()).map(({ command, from }) => [
        command.id,
        command.hotkey,
        from,
      ]);
    const show = ['acme.settings.show', 'Ctrl+Shift+S', 'module'];

    await deskSettings.setShortcut('acme.settings.reset', 'alt+r');
    await expect(keys()).resolves.toEqual([show, ['acme.settings.reset', 'Alt+R', 'user']]);
    await expect(
      deskSettings.setShortcut('acme.settings.reset', 'Ctrl+Shift+S'),
    ).rejects.toMatchObject({ code: 'conflict', details: { command: 'acme.settings.show' } });
    await expect(deskSettings.setShortcut('acme.settings.reset', 'Ctrl+')).rejects.toMatchObject({
      code: 'invalid_input',
    });
    await expect(deskSettings.setShortcut('acme.settings.hide', 'Alt+H')).rejects.toMatchObject({
      code: 'not_found',
    });
    await deskSettings.setShortcut('acme.settings.reset', null);
    await expect(keys()).resolves.toEqual([show, ['acme.settings.reset', undefined, 'module']]);
    expect(heard, 'no setting changed').toEqual([]);
  });
});
