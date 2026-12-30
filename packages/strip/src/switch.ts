import type { TabSwitch } from '@qordia/protocol';

/** The keys held, and the one pressed. */
const KEYS: Partial<Record<string, TabSwitch>> = {
  'ctrl Tab': { to: 'next' },
  'ctrl shift Tab': { to: 'previous' },
  F6: { to: 'strip' },
};

/** Where the key of `event` goes from anywhere in a window with tabs, if to any. */
export function switchOf(event: KeyboardEvent): TabSwitch | undefined {
  const { key, code, ctrlKey, shiftKey, altKey, metaKey } = event;
  const held = { ctrl: ctrlKey, shift: shiftKey, alt: altKey, meta: metaKey };
  const names = Object.entries(held).flatMap(([name, isHeld]) => (isHeld ? [name] : []));
  // Some keyboards type digits only with Shift, and a key that a program presses may have no place.
  const pressed = /^Digit([1-9])$/.exec(code)?.[1] ?? key;
  const keys = [...names, pressed].join(' ');
  const digit = /^ctrl ([1-9])$/.exec(keys)?.[1];
  return digit === undefined ? KEYS[keys] : { to: 'place', index: Number(digit) - 1 };
}
