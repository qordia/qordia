// @vitest-environment happy-dom
import { connection } from '@qordia/protocol';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { stubLayeredSheets } from './sheet.fixture';

/** Every command the page called. */
let commands: string[] = [];

beforeEach(() => {
  commands = [];
  vi.resetModules();
  vi.stubGlobal('QORDIA_IDENTITY', { appId: 'chart', instanceId: 'c1' });
  vi.stubGlobal('QORDIA_APPROVAL_WAIT_MS', 0);
  vi.stubGlobal('QORDIA_THEME', null);
  vi.stubGlobal('__TAURI_INTERNALS__', {
    transformCallback: () => 1,
    invoke: (command: string) => {
      commands.push(command);
      return Promise.resolve('answered');
    },
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  document.adoptedStyleSheets = [];
});

describe('the preload', () => {
  it('gives the page its connection and window.fdc3, and joins once the DOM has loaded', async () => {
    vi.spyOn(document, 'readyState', 'get').mockReturnValue('loading');
    await import('./preload');

    expect(await connection.invoke('list_windows')).toBe('answered');
    expect(window.fdc3).toBeDefined();
    expect(commands).toEqual(['plugin:qordia|list_windows']);

    document.dispatchEvent(new Event('DOMContentLoaded'));
    await vi.waitFor(() => {
      expect(commands).toContain('plugin:qordia|fdc3_connect');
    });
  });

  it('joins at once in a page that has loaded', async () => {
    await import('./preload');

    await vi.waitFor(() => {
      expect(commands).toContain('plugin:qordia|fdc3_connect');
    });
    expect(commands).not.toContain('plugin:qordia|get_theme');
  });

  it('gives a themed page the desk theme, and keeps it current', async () => {
    vi.stubGlobal('QORDIA_THEME', { variables: { '--q-color-text': '#111' }, fonts: [] });
    const sheets = stubLayeredSheets();

    await import('./preload');

    expect(sheets[0]?.root.style.getPropertyValue('--q-color-text')).toBe('#111');
    await vi.waitFor(() => {
      expect(commands).toContain('plugin:qordia|get_theme');
    });
    expect(commands).toContain('plugin:qordia|watch_events');
  });
});
