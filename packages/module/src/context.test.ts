import type { DesktopAgent } from '@finos/fdc3-standard';
import { createStrings } from '@qordia/i18n';
import type { Monitor, ThemeState } from '@qordia/protocol';
import { describe, expect, it, vi } from 'vitest';

import { createContext } from './context';
import { audit, fakePage } from './page.fixture';

const area = { x: 0, y: 0, width: 1920, height: 1080 };
const english = createStrings(['en'], {}, {});
const main: Monitor = { name: 'main', area, work: { ...area, height: 1040 }, dpi: 96 };

describe("a module's ctx.window", () => {
  it('places the window in whole pixels, on the monitors the runtime lists', async () => {
    const { connection, calls } = fakePage({ list_monitors: [main] });
    const { window } = createContext(audit, connection, {} as DesktopAgent, english);

    await expect(window.monitors()).resolves.toEqual([main]);
    await window.setBounds({
      position: { x: 770.5, y: 350.2 },
      size: { width: 380, height: 340.6 },
    });
    await window.setBounds({ size: { width: 400, height: 300 } });

    expect(calls).toEqual([
      ['list_monitors', undefined],
      ['move_window', { position: { x: 771, y: 350 } }],
      ['resize_window', { size: { width: 380, height: 341 } }],
      ['resize_window', { size: { width: 400, height: 300 } }],
    ]);
  });

  it('places it by moving first and asking again with the monitors then', async () => {
    const { connection, calls } = fakePage({ list_monitors: [main] });
    const { window } = createContext(audit, connection, {} as DesktopAgent, english);
    const asked: Monitor[][] = [];

    await window.place((monitors) => {
      asked.push(monitors);
      return { position: { x: 1500, y: 700 }, size: { width: 360, height: 300 } };
    });

    expect(asked).toEqual([[main], [main]]);
    expect(calls).toEqual([
      ['list_monitors', undefined],
      ['move_window', { position: { x: 1500, y: 700 } }],
      ['list_monitors', undefined],
      ['move_window', { position: { x: 1500, y: 700 } }],
      ['resize_window', { size: { width: 360, height: 300 } }],
    ]);
  });

  it('calls back as the monitors change, until it stops listening', async () => {
    const { connection, hear } = fakePage();
    const { window } = createContext(audit, connection, {} as DesktopAgent, english);
    const changed = vi.fn();

    const listener = await window.onMonitorsChange(changed);
    hear({ type: 'monitors.changed' });
    hear({ type: 'setting.changed', setting: 'position', value: 'top' });
    await listener.unsubscribe();
    hear({ type: 'monitors.changed' });

    expect(changed).toHaveBeenCalledTimes(1);
  });

  it('logs a monitors change handler that fails', async () => {
    const { connection, hear } = fakePage();
    const { window } = createContext(audit, connection, {} as DesktopAgent, english);
    const logged = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const gone = new Error('the window is gone');

    await window.onMonitorsChange(() => Promise.reject(gone));
    hear({ type: 'monitors.changed' });

    await vi.waitFor(() => {
      expect(logged).toHaveBeenCalledWith('Qordia: a monitors change handler failed', gone);
    });
    logged.mockRestore();
  });
});

describe("a module's ctx.theme", () => {
  it('reads the look, picks the mode and hears each new look, as a page does', async () => {
    const dark = { mode: 'dark' } as ThemeState;
    const { connection, calls, hear } = fakePage({ get_theme: dark });
    const { theme } = createContext(audit, connection, {} as DesktopAgent, english);
    const heard = vi.fn();

    await theme.onChange(heard);
    await expect(theme.get()).resolves.toBe(dark);
    await theme.setMode('system');
    hear({ type: 'monitors.changed' });
    hear({ type: 'theme.changed', theme: dark });

    expect(calls).toEqual([
      ['get_theme', undefined],
      ['set_theme_mode', { mode: 'system' }],
    ]);
    expect(heard.mock.calls).toEqual([[dark]]);
  });
});

describe("a module's ctx.auth", () => {
  it('signs the user in and gives up, as the sign-in page does', async () => {
    const { connection, calls } = fakePage({ get_session: 'signedOut' });
    const { auth } = createContext(audit, connection, {} as DesktopAgent, english);

    await expect(auth.getSession()).resolves.toBe('signedOut');
    await auth.signIn();
    await auth.cancelSignIn();

    expect(calls).toEqual([
      ['get_session', undefined],
      ['sign_in', undefined],
      ['cancel_sign_in', undefined],
    ]);
  });
});
