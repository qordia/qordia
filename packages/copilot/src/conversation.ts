/** The chat as people read it: questions, answers, steps, and cards that ask something of them. */
import type { Happening, Use } from './chat';
import { el } from './dom';
import { drawMarkdown } from './markdown';
import { type State, type Titles, drawStep, learnTitles, lineOf } from './steps';
import type { OwnStrings } from './strings';

/** How far from its end, in pixels, a chat still follows what comes. */
const NEAR_END = 48;

export class Conversation {
  readonly element: HTMLElement;
  /** Tells screen readers what matters, once, rather than each piece of an answer as it comes. */
  readonly status = el('p', 'unseen');
  readonly #strings: OwnStrings;
  readonly #reads: ReadonlySet<string>;
  readonly #titles: Titles = new Map();
  /** The steps that wait for their answer, by the id of their use. */
  readonly #waiting = new Map<string, { use: Use; drawn: HTMLElement }>();
  /** The answer that comes now, and its Markdown so far. */
  #answer: { drawn: HTMLElement; text: string } | undefined;
  /** The frame in which the answer is drawn next. */
  #frame: number | undefined;

  /** The tools that `reads` names change nothing, so the desk asks about them only if its policy says so. */
  constructor(strings: OwnStrings, reads: ReadonlySet<string>) {
    this.#strings = strings;
    this.#reads = reads;
    this.element = el('main', 'conversation');
    this.element.setAttribute('aria-label', strings.text('conversation'));
    this.element.tabIndex = 0;
    this.status.setAttribute('role', 'status');
  }

  /** Shows `children` in place of everything. */
  show(...children: HTMLElement[]): void {
    this.#waiting.clear();
    this.#answer = undefined;
    this.element.replaceChildren(...children);
  }

  /** Adds `child` at the end, and stays there if the reader is. */
  add(child: HTMLElement): void {
    this.#follow(() => {
      this.element.append(child);
    });
  }

  /** Takes away the cards, whose buttons are about what came before. */
  dropCards(): void {
    for (const card of this.element.querySelectorAll('.card')) card.remove();
  }

  /** Adds `last`, and has screen readers say what it is headed. */
  announce(last: HTMLElement): void {
    this.add(last);
    this.status.textContent = (last.querySelector('h2') ?? last).textContent;
  }

  tell(happening: Happening): void {
    const { type } = happening;
    if (type !== 'text') {
      this.#drawAnswer();
      this.#answer = undefined;
    }
    if (type === 'question') this.add(el('p', 'question', happening.text));
    if (type === 'text') this.#tellText(happening.text);
    if (type === 'use') this.#tellUse(happening.use);
    if (type === 'answer') this.#tellState(happening.id, happening.answer);
  }

  /** The answer is over: what still waits no longer does, and a screen reader gets the text. */
  end(): void {
    for (const id of this.#waiting.keys()) this.#tellState(id, 'gone');
    this.#drawAnswer();
    const text = this.#answer?.drawn.textContent ?? '';
    if (text !== '') this.status.textContent = text;
    this.#answer = undefined;
  }

  #tellText(text: string): void {
    if (this.#answer === undefined) {
      this.#answer = { drawn: el('div', 'answer'), text: '' };
      this.add(this.#answer.drawn);
    }
    this.#answer.text += text;
    // Many pieces may come at once, of which only the last drawing is seen.
    this.#frame ??= requestAnimationFrame(() => {
      this.#drawAnswer();
    });
  }

  #drawAnswer(): void {
    if (this.#frame !== undefined) cancelAnimationFrame(this.#frame);
    this.#frame = undefined;
    const answer = this.#answer;
    if (answer === undefined) return;
    this.#follow(() => {
      drawMarkdown(answer.drawn, answer.text);
    });
  }

  #tellUse(use: Use): void {
    const last = this.element.lastElementChild;
    const list = last?.className === 'steps' ? last : el('ul', 'steps');
    const drawn = el('li', '');
    this.#waiting.set(use.id, { use, drawn });
    this.#follow(() => {
      if (list !== last) this.element.append(list);
      list.append(drawn);
      this.#tellState(use.id, 'waits');
    });
  }

  #tellState(id: string, state: State): void {
    const step = this.#waiting.get(id);
    if (step === undefined) return;
    if (state !== 'waits') this.#waiting.delete(id);
    const { use, drawn } = step;
    if (typeof state === 'object' && use.tool === 'find_apps') learnTitles(this.#titles, state);
    const line = lineOf(this.#strings, this.#titles, use, state);
    const hint =
      state === 'waits' && !this.#reads.has(use.tool) ? this.#strings.text('mayAsk') : '';
    this.#follow(() => {
      drawn.replaceChildren(drawStep(line, use, state));
      if (hint !== '') drawn.append(el('p', 'muted', hint));
    });
    this.status.textContent = `${line}. ${hint}`;
  }

  /** Does `change`, and shows the end again if it was shown before. */
  #follow(change: () => void): void {
    const { element } = this;
    const atEnd = element.scrollHeight - element.scrollTop - element.clientHeight < NEAR_END;
    change();
    if (atEnd) element.scrollTop = element.scrollHeight;
  }
}
