import { expect, it, vi } from 'vitest';

import { createDemo } from './demo';
import { DESKS } from './desks';
import type { startDesk } from './live';

it('says what the windows heard, and shows it', async () => {
  const { demo, pick, join } = createDemo();

  await pick('Mill Vets');
  expect(demo.said).toBe(
    'Customers said Mill Vets on channel 1. Orders, Tickets and this page heard it.',
  );
  expect(demo.shown).toEqual({ two: 'Mill Vets', three: 'Mill Vets' });
  expect(demo.heard).toMatchObject({
    context: { name: 'Mill Vets' },
    metadata: { source: { appId: 'customers' } },
  });

  await join('two', 2);
  expect(demo.said).toBe('Orders is on channel 2. From now on it hears only what is said there.');
  await pick('Castle Print');
  expect(demo.said).toBe(
    'Customers said Castle Print on channel 1. Tickets and this page heard it. Orders missed it.',
  );
  expect(demo.shown.two).toBe('Mill Vets');

  await join('one', 2);
  expect(demo.said).toBe('Customers is on channel 2. From now on it talks there.');
  await pick('Hill Cycles');
  expect(demo.said).toBe(
    'Customers said Hill Cycles on channel 2. Orders heard it. Tickets and this page missed it.',
  );
  expect(demo.heard?.context.name).toBe('Castle Print');

  await join('three', 2);
  await pick('Elm Bakery');
  expect(demo.said).toContain('Orders and Tickets heard it. This page missed it.');
});

it('takes clicks in turn, from before the desk has started', async () => {
  const { demo, pick, open } = createDemo();

  void pick('Mill Vets');
  void open(DESKS[1]);
  await pick('Hill Cycles');
  expect(demo).toMatchObject({ picked: 'EUR/USD', on: { one: 1, two: 1, three: 1 } });
  await pick('USD/JPY');
  expect(demo.shown).toEqual({ two: 'USD/JPY', three: 'USD/JPY' });
});

it('says so when the runtime does not load, and tries again at the next click', async () => {
  const log = vi.spyOn(console, 'error').mockImplementation(() => undefined);
  const say = vi.fn(() => Promise.resolve());
  const start = vi
    .fn<typeof startDesk>(() =>
      Promise.resolve({
        say,
        join: () => Promise.resolve(),
        ask: () => Promise.reject(new Error()),
      }),
    )
    .mockRejectedValueOnce(new Error('offline'));
  const { demo, pick } = createDemo(start);

  await pick('Mill Vets');
  expect(demo.said).toContain('could not start Qordia');
  expect(demo.picked).toBe('Elm Bakery');
  await pick('Mill Vets');
  expect(say).toHaveBeenCalledExactlyOnceWith('Mill Vets');
  expect(demo.picked).toBe('Mill Vets');
  log.mockRestore();
});
