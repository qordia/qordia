// @vitest-environment happy-dom
import type { StripAsk } from '@qordia/protocol';
import { beforeEach, expect, test, vi } from 'vitest';

import { dragTabs } from './drag';

const ask = vi.fn<(ask: StripAsk) => void>();
const capture = vi.fn();
const release = vi.fn();
let list: HTMLElement;
let order: string[];

/** What the pointer does at `x`, `y`, on the part `on` of a tab, or on the strip. */
const point = (type: string, x: number, y: number, on: Element = list, button = 0) => {
  const how = { clientX: x, clientY: y, button, buttons: 1, pointerId: 1, bubbles: true };
  on.dispatchEvent(new PointerEvent(type, how));
};
const tab = (id: string) => list.querySelector(`#${id}`) ?? list;
const place = (of: Element, left: number, right: number) => {
  vi.spyOn(of, 'getBoundingClientRect').mockReturnValue(new DOMRect(left, 0, right - left, 36));
};

beforeEach(() => {
  vi.clearAllMocks();
  order = ['a', 'b', 'c'];
  document.body.innerHTML = `<div>${order.map((id) => `<p id="${id}"><b></b></p>`).join('')}</div>`;
  list = document.querySelector('div') ?? document.body;
  Object.assign(list, { setPointerCapture: capture, releasePointerCapture: release });
  place(list, 0, 400);
  const parts = (id: string) => {
    const it = tab(id);
    return { tab: it as HTMLElement, close: it.querySelector('b') as HTMLElement };
  };
  const tabs = () => {
    order.forEach((id, index) => {
      place(tab(id), index * 100, index * 100 + 100);
    });
    return new Map(order.map((id) => [id, parts(id)]));
  };
  dragTabs(list, tabs, ask);
});

test('a tab goes where the pointer takes it in the strip, and once to each place', () => {
  point('pointerdown', 20, 10, tab('a'));
  expect(capture).toHaveBeenCalledWith(1);
  for (const x of [30, 99, 110, 150]) point('pointermove', x, 10);
  order = ['b', 'a', 'c'];
  // A little out of the strip is still in it, and beside the tabs is no place.
  for (const [x, y] of [
    [160, 59],
    [250, -24],
    [390, 10],
  ] as const) {
    point('pointermove', x, y);
  }
  point('pointerup', 390, 10);
  point('pointermove', 20, 10);
  expect(ask.mock.calls).toEqual([
    [{ instanceId: 'a', what: 'place', index: 1 }],
    [{ instanceId: 'a', what: 'place', index: 2 }],
    [{ instanceId: 'a', what: 'page' }],
  ]);
});

test.each([
  [150, 61],
  [150, -25],
  [-25, 10],
  [425, 10],
])('a tab leaves the strip once the pointer is far from it, as at %i, %i', (x, y) => {
  point('pointerdown', 150, 10, tab('b'));
  point('pointermove', x, y);
  point('pointermove', x, y);
  point('pointerup', x, y);
  expect(ask.mock.calls).toEqual([[{ instanceId: 'b', what: 'drag' }]]);
  expect(release).toHaveBeenCalledWith(1);
});

test('no other press takes hold of a tab', () => {
  const close = tab('b').querySelector('b') ?? list;
  point('pointerdown', 190, 10, close);
  point('pointerdown', 390, 10);
  point('pointerdown', 150, 10, tab('b'), 1);
  point('pointermove', 150, 90);
  point('pointerup', 150, 90);
  point('pointerdown', 150, 10, tab('b'));
  point('lostpointercapture', 150, 10);
  point('pointermove', 150, 90);
  point('pointerdown', 150, 10, tab('b'));
  // The button came up unheard.
  for (const buttons of [0, 1]) {
    const how = { clientX: 150, clientY: 90, buttons, bubbles: true };
    list.dispatchEvent(new PointerEvent('pointermove', how));
  }
  expect(ask).not.toHaveBeenCalled();
});
