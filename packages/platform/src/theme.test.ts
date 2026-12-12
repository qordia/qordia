import type { Connection, DeskEvent, ThemeState } from '@qordia/protocol';
import { describe, expect, it, vi } from 'vitest';

import { createTheme } from './theme';

const light = { mode: 'light' } as ThemeState;
const dark = { mode: 'dark' } as ThemeState;

/** A connection whose `get_theme` answers with `answer`, and whose events `hear` sends. */
function page(answer: () => Promise<unknown>) {
  let watcher: ((event: DeskEvent) => void) | undefined;
  const unsubscribe = vi.fn(() => Promise.resolve());
  const connection = {
    invoke: answer,
    watch: (handler: (event: DeskEvent) => void) => {
      watcher = handler;
      return Promise.resolve({ unsubscribe });
    },
  } as Connection;
  const hear = (theme: ThemeState): void => watcher?.({ type: 'theme.changed', theme });
  return { connection, hear, unsubscribe };
}

describe('theme.subscribe', () => {
  it('calls back with the look now, unless a newer one came first, then with each new one', async () => {
    let answer!: (theme: ThemeState) => void;
    const { connection, hear } = page(() => new Promise((resolve) => (answer = resolve)));
    const heard: ThemeState[] = [];

    const subscribed = createTheme(connection).subscribe((theme) => heard.push(theme));
    await vi.waitFor(() => {
      expect(answer).toBeDefined();
    });
    hear(dark);
    answer(light);
    await subscribed;
    hear(light);

    expect(heard).toEqual([dark, light]);
  });

  it('stops listening when it cannot read the look', async () => {
    const refused = new Error('refused');
    const { connection, unsubscribe } = page(() => Promise.reject(refused));

    await expect(createTheme(connection).subscribe(vi.fn())).rejects.toBe(refused);

    expect(unsubscribe).toHaveBeenCalledOnce();
  });
});
