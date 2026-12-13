// @vitest-environment happy-dom
import { type Catalogs, createStrings } from '@qordia/i18n';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { createHistory } from './history';
import { english } from './strings';

afterEach(() => {
  vi.useRealTimers();
});

/** The heading, the clear button and a card's line of who and when, as a history shows them. */
function shown(chain: string[], given: Catalogs): (string | null | undefined)[] {
  vi.useFakeTimers();
  vi.setSystemTime(new Date(2026, 11, 12, 14, 5));
  const strings = createStrings(chain, given, { en: english });
  const history = createHistory({ press: vi.fn(), close: vi.fn(), changed: vi.fn() }, strings);
  const app = { appId: 'blotter', title: 'Blotter' };
  history.add({ id: 'n1', app, title: 'Filled', actions: [] });
  return ['h1', 'header .q-button', '.q-toast-from'].map(
    (selector) => history.panel.querySelector(selector)?.textContent,
  );
}

describe("the notification center's history", () => {
  it("shows the desk's strings over its own, and each time, in the user's locale", () => {
    const given = { fr: { clearAll: 'Tout effacer' } };

    expect(shown(['fr', 'en'], given)).toEqual(['Notifications', 'Tout effacer', 'Blotter, 14:05']);
  });

  it("writes each time as the user's locale does, though its strings are English", () => {
    expect(shown(['en-GB', 'en'], {})[2]).toBe('Blotter, 14:05');
    expect(shown(['en-US', 'en'], {})[2]).toBe('Blotter, 02:05 PM');
  });
});
