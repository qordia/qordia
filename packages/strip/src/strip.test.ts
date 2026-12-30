// @vitest-environment happy-dom
import type { StripAsk, StripLayout, StripState } from '@qordia/protocol';
import { beforeEach, expect, test, vi } from 'vitest';

import { createStrip } from './strip';

const ask = vi.fn<(ask: StripAsk) => void>();
const lay = vi.fn<(layout: StripLayout) => void>();
let list: HTMLElement;
let show: (state: StripState) => void;

const state = (ids: string[], shown: string, more: Partial<StripState> = {}): StripState => ({
  lang: 'en',
  label: 'Tabs',
  close: 'Close',
  shown,
  tabs: ids.map((id) => ({ instanceId: id, title: `App ${id}`, byAgent: false })),
  ...more,
});
const tabs = () => [...list.querySelectorAll<HTMLElement>('[role=tab]')];
const press = (key: string, how: KeyboardEventInit = {}) => {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...how });
  document.activeElement?.dispatchEvent(event);
  return event.defaultPrevented;
};

beforeEach(() => {
  ask.mockClear();
  document.body.innerHTML = '<div role="tablist"></div>';
  list = document.querySelector<HTMLElement>('[role=tablist]') ?? document.body;
  show = createStrip(list, ask, lay);
});

test('a strip has a tab for each window, and one stop for the Tab key', () => {
  show(state(['a', 'b', 'c'], 'b'));
  expect(list.getAttribute('aria-label')).toBe('Tabs');
  expect(tabs().map((tab) => tab.querySelector('.title')?.textContent)).toEqual([
    'App a',
    'App b',
    'App c',
  ]);
  expect(tabs().map((tab) => tab.getAttribute('aria-selected'))).toEqual([
    'false',
    'true',
    'false',
  ]);
  expect(tabs().map((tab) => tab.tabIndex)).toEqual([-1, 0, -1]);
});

test('a tab shows its icon, its channel and the sign of an agent, and only what it has', () => {
  const tab = { instanceId: 'a', title: 'Chart', byAgent: true };
  const icon = 'https://chart.acme.example/icon.png';
  const channel = { name: 'Channel 1', color: '#ff0000' };
  show(state([], 'a', { tabs: [{ ...tab, icon, channel }] }));
  const [shown] = tabs();
  const part = (name: string) => shown?.querySelector<HTMLElement>(`.${name}`);
  expect(shown?.classList.contains('agent')).toBe(true);
  expect(part('icon')?.getAttribute('src')).toBe(icon);
  expect(part('channel')?.getAttribute('aria-label')).toBe('Channel 1');
  expect(part('close')?.title).toBe('Close');

  const { close, ...plain } = state([], 'a', { tabs: [{ ...tab, byAgent: false }] });
  expect(close).toBe('Close');
  show(plain);
  expect(tabs()).toEqual([shown]);
  expect(shown?.classList.contains('agent')).toBe(false);
  expect(['icon', 'channel', 'close'].map((name) => part(name)?.hidden)).toEqual([
    true,
    true,
    true,
  ]);
});

test('the pointer picks a tab, closes one and opens its menu', () => {
  show(state(['a', 'b'], 'a'));
  const [, second] = tabs();
  second?.querySelector<HTMLElement>('.title')?.click();
  second?.querySelector<HTMLElement>('.close')?.click();
  second?.dispatchEvent(new MouseEvent('auxclick', { button: 1 }));
  second?.dispatchEvent(new MouseEvent('auxclick', { button: 2 }));
  const menu = new MouseEvent('contextmenu', {
    clientX: 7.4,
    clientY: 8.6,
    bubbles: true,
    cancelable: true,
  });
  second?.dispatchEvent(menu);
  expect(menu.defaultPrevented).toBe(true);
  expect(ask.mock.calls).toEqual([
    [{ instanceId: 'b', what: 'page' }],
    [{ instanceId: 'b', what: 'close' }],
    [{ instanceId: 'b', what: 'close' }],
    [{ instanceId: 'b', what: 'menu', menu: { x: 7, y: 9, rightToLeft: false } }],
  ]);
});

test('the desk hears once where the tabs are, now and as the strip scrolls or gets another size', () => {
  lay.mockClear();
  show(state(['a', 'b'], 'a'));
  const are = (left: number) => {
    tabs().forEach((tab, index) => {
      const area = new DOMRect(left + index * 100, 4, 99, 32);
      vi.spyOn(tab, 'getBoundingClientRect').mockReturnValue(area);
    });
  };
  are(0);
  vi.stubGlobal('devicePixelRatio', 1.5);
  window.dispatchEvent(new Event('resize'));
  window.dispatchEvent(new Event('resize'));
  show(state(['a', 'b'], 'a', { dropAt: 1 }));
  are(-40);
  list.dispatchEvent(new Event('scroll'));
  expect(lay.mock.calls).toEqual([
    [{ middles: [0, 0] }],
    [{ middles: [74, 224] }],
    [{ middles: [14, 164] }],
  ]);
  vi.unstubAllGlobals();
});

test('the strip shows its tab in front as that or their order changes, and else stays as it is scrolled', () => {
  const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView').mockReturnValue();
  show(state(['a', 'b', 'c'], 'a'));
  show(state(['a', 'b', 'c'], 'a', { dropAt: 2 }));
  expect(scrolled).toHaveBeenCalledTimes(1);
  show(state(['a', 'b', 'c'], 'b'));
  show(state(['b', 'a', 'c'], 'b'));
  expect(scrolled.mock.contexts).toEqual([0, 0, 0].map((_, time) => tabs()[time === 0 ? 1 : 0]));
  scrolled.mockRestore();
});

test('the strip shows where a window would land that the user holds over it', () => {
  const marks = (more: Partial<StripState>) => {
    show(state(['a', 'b'], 'a', more));
    return tabs().map((tab) => tab.className);
  };
  expect(marks({ dropAt: 0 })).toEqual(['tab before', 'tab']);
  expect(marks({ dropAt: 1 })).toEqual(['tab', 'tab before']);
  expect(marks({ dropAt: 2 })).toEqual(['tab', 'tab after']);
  expect(marks({})).toEqual(['tab', 'tab']);
});

test('once the pointer has closed a tab, the page in front gets the keyboard, and only then', () => {
  show(state(['a', 'b', 'c'], 'a'));
  tabs()[0]?.querySelector<HTMLElement>('.close')?.click();
  ask.mockClear();
  show(state(['b', 'c'], 'b'));
  show(state(['b', 'c'], 'c'));
  expect(ask.mock.calls).toEqual([[{ instanceId: 'b', what: 'page' }]]);
});

test('a strip that waits for tabs shows none, and asks nothing', () => {
  show(state(['a', 'b'], 'a'));
  tabs()[0]?.querySelector<HTMLElement>('.close')?.click();
  ask.mockClear();
  show({ lang: 'en', label: 'Tabs', tabs: [] });
  expect(tabs()).toEqual([]);
  show(state(['c', 'd'], 'd'));
  expect(ask).not.toHaveBeenCalled();
});

test.each([
  ['ArrowRight', {}, 'en', 'c'],
  ['ArrowLeft', {}, 'en', 'a'],
  ['ArrowRight', {}, 'ar', 'a'],
  ['ArrowLeft', {}, 'he-IL', 'c'],
  ['Home', {}, 'en', 'a'],
  ['End', {}, 'en', 'c'],
  ['Tab', { ctrlKey: true }, 'en', 'c'],
  ['Tab', { ctrlKey: true, shiftKey: true }, 'en', 'a'],
  ['3', { ctrlKey: true }, 'en', 'c'],
])('%s with %o in %s goes from the second tab to %s', (key, how, lang, to) => {
  show(state(['a', 'b', 'c'], 'b', { lang }));
  tabs()[1]?.focus();
  expect(press(key, how)).toBe(true);
  expect(ask.mock.calls).toEqual([[{ instanceId: to, what: 'show' }]]);
  expect(tabs()[['a', 'b', 'c'].indexOf(to)]).toBe(document.activeElement);
});

test('the arrows go round, and past the end there is no tab to go to', () => {
  show(state(['a', 'b'], 'b'));
  tabs()[1]?.focus();
  press('ArrowRight');
  press('ArrowLeft');
  expect(ask.mock.calls.map(([{ instanceId }]) => instanceId)).toEqual(['a', 'b']);
  expect(press('9', { ctrlKey: true })).toBe(false);
  expect(press('x')).toBe(false);
  expect(press('Tab')).toBe(false);
  expect(ask).toHaveBeenCalledTimes(2);
});

test.each([
  ['Enter', 'page'],
  [' ', 'page'],
  ['Escape', 'page'],
  ['F6', 'page'],
  ['Delete', 'close'],
])('%s asks for: %s', (key, what) => {
  show(state(['a', 'b'], 'b'));
  tabs()[1]?.focus();
  expect(press(key)).toBe(true);
  expect(ask.mock.calls).toEqual([[{ instanceId: 'b', what }]]);
});

test.each([
  [' ', { altKey: true }],
  ['F6', { shiftKey: true }],
  ['Delete', { ctrlKey: true }],
  ['ArrowLeft', { altKey: true }],
])('%s with %o is not for the tabs', (key, how) => {
  show(state(['a', 'b'], 'b'));
  tabs()[1]?.focus();
  expect(press(key, how)).toBe(false);
  expect(ask).not.toHaveBeenCalled();
});

test('the keyboard stays with its tab as that moves, and goes to the one in front if it closes', () => {
  show(state(['a', 'b', 'c'], 'b'));
  tabs()[1]?.focus();
  const [, moved] = tabs();
  show(state(['b', 'a', 'c'], 'b'));
  expect(tabs()[0]).toBe(moved);
  expect(document.activeElement).toBe(moved);
  show(state(['a', 'c'], 'c'));
  expect(document.activeElement).toBe(tabs()[1]);
});

test('the keyboard comes to the tab in front, once it comes to the page', () => {
  show(state(['a', 'b'], 'b'));
  expect(list.contains(document.activeElement)).toBe(false);
  tabs()[0]?.focus();
  window.dispatchEvent(new Event('focus'));
  expect(document.activeElement).toBe(tabs()[1]);
});
