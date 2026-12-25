/**
 * Qordia's launcher: a search box that finds the desk's apps, its saved workspaces and the other
 * modules' commands as the user types, and opens or runs the one they pick. It also saves the desk
 * as a workspace, and deletes the user's own.
 *
 * @packageDocumentation
 */
import { type Monitor, type Placement, defineModule } from '@qordia/module';
import { adoptKit, pickList, serially, tokenVar } from '@qordia/ui-kit';

import manifest from '../qordia-module.json';
import { type Context, type Found, type Step, everything, failed } from './steps';
import { english } from './strings';

const border = tokenVar('color.border');
const sm = tokenVar('space.sm');

const STYLE = `
html, body, main { height: 100%; }
main { box-sizing: border-box; display: flex; flex-direction: column; padding-top: ${tokenVar('space.md')};
  border: 1px solid ${border}; }
.q-launcher-search { margin: 0 ${tokenVar('space.lg')} ${sm}; padding: ${sm} 10px; border: 1px solid ${border};
  border-radius: ${tokenVar('radius.md')}; background: none; color: inherit; font: inherit; }
.q-launcher-results { flex: 1; overflow: auto; }
`;

/** Where the window goes: centred across the primary monitor's work area, a fifth of the way down. */
function top(monitors: Monitor[]): Required<Placement> | undefined {
  const [primary] = monitors;
  if (primary === undefined) {
    return undefined;
  }
  const { x, y, width: across, height: down } = primary.work;
  const { width, height } = manifest.window;
  return { position: { x: x + (across - width) / 2, y: y + down / 5 }, size: { width, height } };
}

/** Whether `event` is an input method's, such as the Enter that ends its composition. */
function isComposing(event: KeyboardEvent): boolean {
  // WebKit sends that Enter after the composition, with only the key code that input methods have.
  // eslint-disable-next-line @typescript-eslint/no-deprecated
  return event.isComposing || event.keyCode === 229;
}

/** The launcher's page: the search box, what matches it, and a line about that or the last pick. */
class Launcher {
  readonly #ctx: Context;
  readonly #search = document.createElement('input');
  readonly #results = document.createElement('div');
  readonly #note = document.createElement('p');
  #step: Step = { asks: '', list: () => [] };
  /** Whether a pick is opening or running, so a second Enter or click does not run it again. */
  #picking = false;

  constructor(ctx: Context) {
    this.#ctx = ctx;
    this.#search.type = 'search';
    this.#search.className = 'q-launcher-search';
    // The page is there before it is first shown, and so is what the box is called.
    this.#search.setAttribute('aria-label', ctx.strings.text('search'));
    this.#search.addEventListener('input', () => {
      this.#filter();
    });
    this.#search.addEventListener('keydown', (event) => {
      if (isComposing(event)) {
        return;
      }
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        this.#results.querySelector('button')?.focus();
      } else if (event.key === 'Enter' && !event.repeat) {
        // The Enter that led to a step does not pick from it too, however long it is held.
        this.#results.querySelector('button')?.click();
      }
    });
    this.#results.className = 'q-launcher-results';
    // Nor does the second click of a double one, where a workspace to delete was a moment ago.
    this.#results.addEventListener(
      'click',
      (event) => {
        if (event.detail > 1) {
          event.stopPropagation();
        }
      },
      { capture: true },
    );
    this.#note.className = 'q-muted';
    this.#note.setAttribute('role', 'status');
    const page = document.createElement('main');
    page.append(this.#search, this.#results, this.#note);
    page.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && !isComposing(event)) {
        this.#leave();
      }
    });
    // Like a flyout, it closes once the user goes to another window.
    globalThis.addEventListener('blur', () => {
      this.hide();
    });
    document.body.replaceChildren(page);
  }

  /** Shows the launcher, with the keyboard, over what it finds now, or over a pick under way. */
  async show(): Promise<void> {
    const { window } = this.#ctx;
    // A save under way soon makes a new list out of date, so its own step stays until it is done.
    const finds = this.#picking ? undefined : everything(this.#ctx);
    const [step] = await Promise.all([finds, window.place(top)]);
    if (step !== undefined && !this.#picking) {
      this.#go(step);
    }
    await window.show({ focus: true });
    this.#search.focus();
  }

  hide(): void {
    this.#ctx.window.hide().catch(failed('hide'));
  }

  /** Lists what `step` has, with the box as it starts out and with the keyboard. */
  #go(step: Step): void {
    this.#step = step;
    this.#search.placeholder = step.asks;
    this.#search.setAttribute('aria-label', step.asks);
    this.#search.value = step.typed ?? '';
    this.#filter();
    this.#search.focus();
  }

  /** Goes back a step. From the first, or while a pick is under way, it hides. */
  #leave(): void {
    const { back } = this.#step;
    if (back === undefined || this.#picking) {
      this.hide();
    } else {
      this.#go(back);
    }
  }

  /** Lists what the step has for what is in the box, and says how much that is or what Enter does. */
  #filter(): void {
    const { strings } = this.#ctx;
    const { back, list: listed, says } = this.#step;
    const typed = this.#search.value.trim();
    const matches = listed(typed);
    const [first] = matches;
    const list = pickList(matches, strings.text('results'), (index) => {
      const found = matches[index];
      if (found !== undefined) {
        this.#pick(found);
      }
    });
    this.#results.replaceChildren(list);
    if (typed === '' && says !== undefined) {
      this.#note.textContent = says;
    } else if (back !== undefined && first !== undefined) {
      this.#note.textContent = strings.text('enter', { title: first.title });
    } else {
      this.#note.textContent = strings.text('found', { count: matches.length });
    }
  }

  /** Does what `found` does, then goes on to its next step or hides; or shows why it could not. */
  #pick(found: Found): void {
    if (this.#picking) {
      return;
    }
    this.#picking = true;
    this.#note.textContent = found.doing ?? '';
    found
      .run()
      .then(
        (next) => {
          if (next === undefined) {
            this.hide();
          } else {
            this.#go(next);
          }
        },
        async (error: unknown) => {
          failed(`pick ${found.title}`)(error);
          this.#note.textContent = error instanceof Error ? error.message : String(error);
          // A window that opened may have taken the keyboard, which hid the launcher.
          await this.#ctx.window.show({ focus: true });
          this.#search.focus();
        },
      )
      .catch(failed('show why'))
      .finally(() => {
        this.#picking = false;
      });
  }
}

export default defineModule({
  strings: { en: english },
  async activate(ctx) {
    adoptKit(STYLE);
    const launcher = new Launcher(ctx);
    const show = serially(() => launcher.show(), failed('show'));
    await ctx.commands.handle(`${ctx.module.id}.show`, show);
  },
});
