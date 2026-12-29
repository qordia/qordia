// @vitest-environment happy-dom
import { type Connection, installConnection } from '@qordia/protocol';
import { afterEach, beforeAll, beforeEach, expect, test, vi } from 'vitest';

const invoke = vi.fn<(command: string, args?: Record<string, unknown>) => Promise<unknown>>();

/** Presses `code`, as `how` says, once the listeners of the page are done with it. */
const press = (code: string, how: KeyboardEventInit = {}) => {
  const key = code.replace(/^Digit/, '');
  const init = { key, code, bubbles: true, cancelable: true, ...how };
  document.body.dispatchEvent(new KeyboardEvent('keydown', init));
  expect(invoke, 'the page has it first').not.toHaveBeenCalled();
  vi.runAllTimers();
};

beforeAll(async () => {
  await import('./keys');
});
beforeEach(() => {
  vi.useFakeTimers();
  invoke.mockReset().mockResolvedValue(undefined);
  installConnection({ invoke, watch: vi.fn() } as unknown as Connection);
});
afterEach(() => {
  vi.useRealTimers();
});

const ctrl = { ctrlKey: true };
test.each([
  ['Tab', ctrl, { to: 'next' }],
  ['Tab', { ...ctrl, shiftKey: true }, { to: 'previous' }],
  ['Digit1', ctrl, { to: 'place', index: 0 }],
  ['Digit9', { ...ctrl, key: 'ç' }, { to: 'place', index: 8 }],
  ['', { ...ctrl, key: '3' }, { to: 'place', index: 2 }],
  ['F6', {}, { to: 'strip' }],
])('%s with %o asks for %o', (code, how, key) => {
  press(code, how);
  expect(invoke.mock.calls).toEqual([['switch_tab', { key }]]);
});

test.each([
  ['Tab', {}],
  ['Tab', { ...ctrl, altKey: true }],
  ['Digit1', {}],
  ['Digit1', { ...ctrl, altKey: true }],
  ['Digit1', { ...ctrl, shiftKey: true }],
  ['Digit1', { ...ctrl, metaKey: true }],
  ['Digit0', ctrl],
  ['F6', { shiftKey: true }],
  ['F6', ctrl],
])('%s with %o stays with the page', (code, how) => {
  press(code, how);
  expect(invoke).not.toHaveBeenCalled();
});

test("a key that the page uses is the page's, wherever it listens", () => {
  const use = (event: Event) => {
    event.preventDefault();
    event.stopPropagation();
  };
  document.body.addEventListener('keydown', use);
  press('Tab', ctrl);
  document.body.removeEventListener('keydown', use);
  window.addEventListener('keydown', use, { once: true });
  press('Tab', ctrl);
  expect(invoke).not.toHaveBeenCalled();
});

test('a refusal is only noted, and so is a page with no connection', async () => {
  const warn = vi.spyOn(console, 'warn').mockReturnValue(undefined);
  invoke.mockRejectedValue(new Error('no'));
  press('F6');
  await vi.waitFor(() => {
    expect(warn).toHaveBeenCalledOnce();
  });
  Reflect.deleteProperty(globalThis, '__QORDIA__');
  invoke.mockClear();
  press('F6');
  expect(warn).toHaveBeenCalledOnce();
});
