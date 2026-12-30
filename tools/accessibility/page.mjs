// What the accessibility checks do in a page besides axe: press Tab, and show it as in a contrast theme.
import { ask, evaluate, sendKey } from '../runtime/devtools.mjs';

/** @typedef {import('../runtime/devtools.mjs').Page} Page */

/** What a control is called. */
export const NAME = '(control) => control.ariaLabel ?? control.textContent';
/** The names of the controls that Tab should reach. */
const CONTROLS = `[...document.querySelectorAll('button, input, select, summary, [tabindex="0"]')]
  .filter((control) => control.checkVisibility() && !control.disabled && control.tabIndex === 0)
  .map(${NAME})`;
/** The name of the control that has the keyboard, and whether it shows that. */
export const FOCUSED = `(({ activeElement: at }) => ({
  name: (${NAME})(at),
  inside: at !== document.body,
  shows: getComputedStyle(at).outlineStyle !== 'none',
}))(document)`;

/**
 * Presses Tab until every control had the keyboard, and prints those that did not or that do not show
 * it. Answers how many those are.
 * @param {Page} target
 * @param {string} title
 */
export async function walk(target, title) {
  const names = /** @type {string[]} */ (await evaluate(target, CONTROLS));
  const missing = new Set(names);
  /** @type {Set<string>} */
  const blank = new Set();
  // Twice round at most, as the page may open with the keyboard on any of them.
  for (let left = 2 * names.length + 2; left > 0 && missing.size > 0; left -= 1) {
    for (const type of ['keyDown', 'keyUp']) {
      await sendKey(target, { type, key: 'Tab', code: 'Tab', windowsVirtualKeyCode: 9 });
    }
    const { name, inside, shows } =
      /** @type {{ name: string, inside: boolean, shows: boolean }} */ (
        await evaluate(target, FOCUSED)
      );
    missing.delete(name);
    if (inside && !shows) blank.add(name);
  }
  for (const name of missing) console.error(`${title}: Tab does not reach "${name}"`);
  for (const name of blank)
    console.error(`${title}: "${name}" does not show that it has the keyboard`);
  return missing.size + blank.size;
}

/**
 * Has the page show as in a Windows contrast theme, if `contrast`, until the socket this answers closes.
 * @param {Page} target
 * @param {boolean} contrast
 */
export async function emulate(target, contrast) {
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  const features = [{ name: 'forced-colors', value: contrast ? 'active' : 'none' }];
  const { error } = await ask(socket, 'Emulation.setEmulatedMedia', { features }, 10_000);
  if (error) throw new Error(error.message);
  return socket;
}
