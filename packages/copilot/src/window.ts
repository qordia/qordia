/** The copilot's window, once the desk has given it a model. */
import { unlessAborted } from '@qordia/protocol';
import { button, failures, redraw } from '@qordia/ui-kit';

import { changedToolCard, failureCard, limitCard } from './cards';
import { type Shared, nameOf } from './channel';
import { Chat, type Happening, type NewSetting, happenings } from './chat';
import { Chats, type Kept } from './chats';
import { type Composer, createComposer } from './composer';
import { Conversation } from './conversation';
import type { Desk } from './desk';
import { el } from './dom';
import { drawKept } from './kept';
import type { ModelEndpoint } from './model';
import type { Asks, DescribedTool } from './setting';
import type { OwnStrings } from './strings';

const failed = failures('the copilot');

/** What comes of a question, until `signal` stops it. */
type Happens = (signal: AbortSignal) => AsyncIterable<Happening>;

export class CopilotWindow {
  readonly #strings: OwnStrings;
  readonly #endpoint: ModelEndpoint;
  readonly #newSetting: NewSetting;
  readonly #chats: Chats;
  readonly #conversation: Conversation;
  readonly #composer: Composer;
  readonly #newChat: HTMLButtonElement;
  readonly #toChats: HTMLButtonElement;
  /** What to ask first, while nothing is asked yet. */
  readonly #start = el('div', 'start');
  #shared: Shared | undefined;
  /** The chat that is open, and its id among those that are kept. */
  #id: string = crypto.randomUUID();
  #chat: Chat;
  /** Counts what the window was asked to show, so that what loads slowly takes the place of nothing newer. */
  #turn = 0;
  /** Stops the answer that comes now. */
  #answers: AbortController | undefined;

  constructor(
    strings: OwnStrings,
    { state }: Pick<Desk, 'state'>,
    endpoint: ModelEndpoint,
    /** The names of the tools that change nothing. */
    reads: ReadonlySet<string>,
    settings: (asks: Pick<Asks, 'approve' | 'away'>) => NewSetting,
  ) {
    this.#strings = strings;
    this.#endpoint = endpoint;
    this.#newSetting = settings({
      approve: (server, tool) => this.#approve(server, tool),
      away: (server) => {
        this.#conversation.add(el('p', 'muted', strings.text('serverAway', { server })));
      },
    });
    this.#chat = new Chat(this.#newSetting);
    this.#chats = new Chats(state);
    this.#conversation = new Conversation(strings, reads);
    this.#composer = createComposer(
      strings,
      (question) => {
        this.#ask(question);
      },
      () => this.#answers?.abort(new Error('stopped')),
    );
    this.#newChat = button(strings.text('newChat'), 'q-flat', () => {
      this.#take(crypto.randomUUID());
      this.#showChat();
    });
    this.#toChats = button('', 'q-flat', () => {
      if (this.#composer.element.hidden) this.#showChat();
      else this.#showChats().catch(failed('list the chats'));
    });
  }

  /** Shows the window, with a new chat, under what `strip` tells of the channel. */
  show(strip: HTMLElement | undefined): void {
    const model = el('span', '', this.#endpoint.model.name);
    model.title = this.#strings.text('model');
    if (strip !== undefined) this.#composer.element.prepend(strip);
    document.body.replaceChildren(
      el('header', 'bar', this.#newChat, this.#toChats, model),
      this.#conversation.element,
      this.#composer.element,
      this.#conversation.status,
    );
    this.#showChat();
  }

  /** Suggests questions about what is `shared` now. */
  sees(shared: Shared): void {
    this.#shared = shared;
    this.#drawStart();
  }

  /** Has the chat `id`, which has `messages`, be the open one. */
  #take(id: string, messages?: Chat['messages']): void {
    this.#id = id;
    this.#chat = new Chat(this.#newSetting, messages);
  }

  /** Shows the chat that is open. */
  #showChat(): void {
    this.#turn += 1;
    const { messages } = this.#chat;
    this.#showsChats(false);
    this.#conversation.show();
    for (const happening of happenings(messages)) this.#conversation.tell(happening);
    this.#conversation.end();
    this.#conversation.status.textContent = '';
    if (messages.length === 0) {
      this.#drawStart();
      this.#conversation.add(this.#start);
    }
    this.#composer.focus();
  }

  #drawStart(): void {
    const { context } = this.#shared ?? {};
    const what = context === undefined ? '' : nameOf(context);
    const sees = this.#shared !== undefined && !this.#shared.unread;
    const questions =
      what === ''
        ? (['tryWindows', 'tryApps'] as const)
        : (['tryOpen', 'tryWindows', 'tryWhich'] as const);
    const intro = sees ? [this.#strings.text('startSees')] : [];
    redraw(this.#start, [
      el('h1', '', this.#strings.text('startTitle')),
      el('p', '', [...intro, this.#strings.text('startText')].join(' ')),
      ...questions.map((name) => {
        const question = this.#strings.text(name, { what });
        const made = button(question, 'q-button', () => {
          this.#ask(question);
        });
        made.dataset['key'] = name;
        return made;
      }),
    ]);
  }

  /** Has `show` show what `loads`, unless the window was asked for something else by then. */
  async #next<T>(loads: Promise<T>, show: (loaded: T) => void): Promise<void> {
    this.#turn += 1;
    const turn = this.#turn;
    const loaded = await loads;
    if (turn === this.#turn) show(loaded);
  }

  /** Lists the chats that are kept, in place of the one that is open. */
  #showChats(): Promise<void> {
    return this.#next(this.#chats.list(), (kept) => {
      this.#drawChats(kept);
    });
  }

  #drawChats(kept: Kept[]): void {
    this.#showsChats(true);
    this.#conversation.show(
      ...drawKept(
        this.#strings,
        kept,
        (chat) => void this.#open(chat).catch(failed('open the chat')),
        (chats) => void this.#delete(chats).catch(failed('delete the chats')),
      ),
    );
  }

  async #open({ id }: Kept): Promise<void> {
    if (id === this.#id) {
      this.#showChat();
      return;
    }
    await this.#next(this.#chats.open(id), (messages) => {
      this.#take(id, messages);
      this.#showChat();
    });
  }

  #delete(chats: Kept[]): Promise<void> {
    if (chats.some(({ id }) => id === this.#id)) this.#take(crypto.randomUUID());
    const left = this.#chats.delete(chats).then(() => this.#chats.list());
    return this.#next(left, (kept) => {
      this.#drawChats(kept);
      this.#toChats.focus();
    });
  }

  #showsChats(shows: boolean): void {
    this.#composer.element.hidden = shows;
    this.#toChats.textContent = this.#strings.text(shows ? 'back' : 'chats');
  }

  #ask(question: string): void {
    this.#start.remove();
    this.#conversation.tell({ type: 'question', text: question });
    this.#composer.focus();
    this.#run((signal) => this.#chat.ask(question, signal));
  }

  /** Shows what `happens` until it is over, and keeps the chat. */
  #run(happens: Happens): void {
    this.#turn += 1;
    this.#conversation.dropCards();
    const answers = new AbortController();
    this.#answers = answers;
    this.#busy(true);
    void this.#tell(happens, answers.signal).then((last) => {
      // What still asks the user something no longer does.
      answers.abort(new Error('answered'));
      this.#conversation.end();
      if (last !== undefined) this.#conversation.announce(last);
      this.#answers = undefined;
      this.#busy(false);
      this.#chats.keep(this.#id, this.#chat.messages).catch(failed('keep the chat'));
    });
  }

  /** Tells what `happens`, and answers what is left to say if it was cut short. */
  async #tell(happens: Happens, signal: AbortSignal): Promise<HTMLElement | undefined> {
    const goOn = () => {
      this.#composer.focus();
      this.#run((again) => this.#chat.goOn(again));
    };
    try {
      for await (const happening of happens(signal)) {
        if (happening.type !== 'end') this.#conversation.tell(happening);
        else if (happening.why === 'limit') return limitCard(this.#strings, goOn);
        else return this.#note(happening.why);
      }
      return undefined;
    } catch (error) {
      if (signal.aborted) return this.#note('stopped');
      failed('answer')(error);
      return failureCard(this.#strings, error, this.#endpoint.id, goOn);
    }
  }

  #note(name: 'stopped' | 'tooLong' | 'keptBack'): HTMLElement {
    return el('p', 'muted', this.#strings.text(name));
  }

  #busy(answers: boolean): void {
    this.#composer.busy(answers);
    this.#newChat.disabled = answers;
    this.#toChats.disabled = answers;
  }

  /**
   * Asks the user whether the copilot may use `tool` as `server` describes it now. If they stop it, or
   * did so before the server told of the change, that is no answer, and the next chat asks again.
   */
  #approve(server: string, tool: DescribedTool): Promise<boolean> {
    const signal = this.#answers?.signal;
    if (signal === undefined) return Promise.reject(new Error('stopped'));
    const answer = new Promise<boolean>((resolve) => {
      const answered = (allowed: boolean) => {
        this.#composer.focus();
        resolve(allowed);
      };
      this.#conversation.announce(changedToolCard(this.#strings, server, tool, answered));
    });
    return unlessAborted(answer, signal, () => {
      this.#conversation.dropCards();
      return Promise.resolve();
    });
  }
}
