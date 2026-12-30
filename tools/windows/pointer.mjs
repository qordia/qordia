// The pointer, and where the user sees windows, for a test that drags them. See `Pointer.cs`.
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

import { notRun } from '../runtime/launch.mjs';
import { startPowershell } from '../runtime/programs.mjs';

/** What a drag takes: the title bar, or an edge. */
/** @typedef {'title' | 'left' | 'right'} Part */
/** @typedef {'maximised' | 'minimised' | ''} State */
/** @typedef {{ left: number, top: number, right: number, bottom: number }} Area */
/** @typedef {{ x: number, y: number }} Dot */
/** The keys that the user holds or presses meanwhile. */
/** @typedef {'' | 'ctrl' | 'escape' | 'ctrl escape'} Held */

const PROGRAM = ['Pointer.cs', 'Pictures.cs']
  .map((name) => `'${fileURLToPath(new URL(name, import.meta.url))}'`)
  .join(', ');

export class Pointer {
  #child;
  #gone;
  #answers;

  /** @param {number} pid the process whose windows it drags */
  constructor(pid) {
    this.pid = pid;
    const script = `Add-Type -Path ${PROGRAM} -ReferencedAssemblies System.Drawing, System.Windows.Forms; [Pointer]::Serve()`;
    const child = startPowershell(script);
    this.#child = child;
    // From now on, as it ends by itself once it cannot do something.
    this.#gone = once(child, 'exit');
    this.#answers = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  }

  /**
   * @param {string} method
   * @param {...(string | number)} rest
   */
  async ask(method, ...rest) {
    this.#child.stdin.write(`${[method, ...rest].join('\t')}\n`);
    const answer = /** @type {IteratorResult<string, undefined>} */ (await this.#answers.next());
    if (answer.done) throw new Error(`cannot ${method} ${rest.join(' ')}`);
    return answer.value;
  }

  /**
   * What the method `method` answers about the window titled `title`.
   * @param {string} method
   * @param {string} title
   * @param {...(string | number)} rest
   */
  of(method, title, ...rest) {
    return this.ask(method, this.pid, title, ...rest);
  }

  /**
   * Types `keys` in the window titled `title`, which has the keyboard, and picks an item with each of
   * `letters` in the menus that opens.
   * @param {string} title
   * @param {string} keys
   * @param {string} [letters]
   */
  async type(title, keys, letters = '') {
    await this.of('Type', title, keys, letters);
  }

  /**
   * What the user sees of the window titled `title`.
   * @param {string} title
   */
  async seen(title) {
    return area(await this.of('Seen', title));
  }

  /**
   * How many pixels one of a screen without scaling is where the window titled `title` is.
   * @param {string} title
   */
  async scale(title) {
    return Number(await this.of('Dpi', title)) / 96;
  }

  /** Whether input reaches the desktop. If it does not, it says that nothing ran. */
  async works() {
    const works = (await this.ask('Works')) === 'True';
    if (!works) {
      const why = 'Nothing can move the pointer here: unlock the session, or connect to it.';
      notRun('windows', why);
    }
    return works;
  }

  /** The left and top of a screen besides the primary one. If there is none, it says what did not run. */
  async second() {
    const [left, top] = (await this.ask('Second')).split(' ').map(Number);
    if (left !== undefined && top !== undefined) return { left, top };
    notRun('windows', 'There is one screen, so nothing went to another.');
    return undefined;
  }

  /**
   * Has the window titled `title` maximised, minimised, or at its own place if `state` is empty.
   * @param {string} title
   * @param {State} state
   */
  async show(title, state) {
    await this.of('Show', title, state);
  }

  /**
   * Waits until the window titled `title` is so.
   * @param {string} title
   * @param {State} state
   */
  async becomes(title, state) {
    await this.of('Becomes', title, state);
  }

  /**
   * Drags the window titled `title` by its `part`, and returns what the user then sees of it.
   * @param {string} title
   * @param {Part} part
   * @param {number} across
   * @param {number} down
   * @param {Held} [held]
   */
  async drag(title, part, across, down, held = '') {
    return area(await this.of('Drag', title, part, across, down, held));
  }

  /**
   * Drags whatever is at `from` to `to` over `ms`.
   * @param {Dot} from
   * @param {Dot} to
   * @param {Held} [held]
   * @param {number} [ms]
   */
  async go(from, to, held = '', ms = 250) {
    const places = [from.x, from.y, to.x, to.y].map(Math.round);
    await this.ask('Go', ...places, held, ms);
  }

  /**
   * Puts the window titled `title` somewhere, as a program does.
   * @param {string} title
   * @param {number} left
   * @param {number} top
   * @param {number} width
   * @param {number} height
   */
  async put(title, left, top, width, height) {
    return area(await this.of('Put', title, left, top, width, height));
  }

  async stop() {
    this.#child.stdin.end();
    await this.#gone;
  }
}

/**
 * Runs `test` with a pointer for the windows of the process `pid`.
 * @template T
 * @param {number} pid
 * @param {(pointer: Pointer) => Promise<T>} test
 */
export async function withPointer(pid, test) {
  const pointer = new Pointer(pid);
  try {
    return await test(pointer);
  } finally {
    await pointer.stop();
  }
}

/** @param {string} said */
function area(said) {
  const [left = 0, top = 0, right = 0, bottom = 0] = said.split(' ').map(Number);
  return { left, top, right, bottom };
}
