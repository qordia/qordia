/** Where the user writes, under what the copilot sees of the channel. */
import { type Shared, nameOf } from './channel';
import { el } from './dom';
import type { OwnStrings } from './strings';

export interface Composer {
  element: HTMLFormElement;
  /** Whether the copilot answers now, which the button then stops. */
  busy(answers: boolean): void;
  focus(): void;
}

/** The box for a question: Enter sends it, and Shift+Enter starts a new line. */
export function createComposer(
  strings: OwnStrings,
  ask: (question: string) => void,
  stop: () => void,
): Composer {
  const box = el('textarea', '');
  box.rows = 1;
  box.setAttribute('aria-label', strings.text('question'));
  box.placeholder = strings.text('placeholder');
  const send = el('button', 'q-button send', strings.text('ask'));
  const element = el('form', 'composer', el('div', 'box', box, send));
  let answers = false;
  element.addEventListener('submit', (event) => {
    event.preventDefault();
    if (answers) {
      stop();
      return;
    }
    const question = box.value.trim();
    if (question === '') return;
    box.value = '';
    ask(question);
  });
  box.addEventListener('keydown', (event) => {
    // An input method takes Enter for itself while it composes a word.
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return;
    event.preventDefault();
    if (!answers) element.requestSubmit();
  });
  return {
    element,
    busy(now) {
      answers = now;
      send.textContent = strings.text(now ? 'stop' : 'ask');
      send.classList.toggle('send', !now);
    },
    focus() {
      box.focus();
    },
  };
}

/** The strip that shows what the channel holds, with a switch that keeps it from the copilot. */
export function createStrip(strings: OwnStrings) {
  const sees = el('input', '');
  sees.type = 'checkbox';
  sees.checked = true;
  const says = el('span', '');
  const sign = el('i', '');
  sign.setAttribute('role', 'img');
  const element = el('div', 'strip', sign, says, el('label', '', sees, strings.text('letItSee')));
  return {
    element,
    seen: () => sees.checked,
    show(shared: Shared) {
      const { id = '', displayMetadata = {} } = shared.channel ?? {};
      const { name = id, color = '', glyph = '' } = displayMetadata;
      sign.hidden = shared.channel === null;
      sign.textContent = glyph;
      sign.setAttribute('aria-label', name);
      sign.title = name;
      sign.style.setProperty('--channel', color);
      says.replaceChildren(...sharedAs(strings, shared));
    },
  };
}

function sharedAs(strings: OwnStrings, shared: Shared): (Node | string)[] {
  const { channel, context, from, unread } = shared;
  if (channel === null) return [strings.text('noChannel')];
  if (unread) return [strings.text('notRead')];
  if (context === undefined) return [strings.text('nothingShared')];
  const by = from === undefined ? '' : `, ${strings.text('sharedBy', { app: from })}`;
  return [el('b', '', nameOf(context)), by];
}
