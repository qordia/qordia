import type { InspectedChannel, InspectedContext } from '@qordia/module';

import { element, table } from './dom';
import { type OwnStrings, texts } from './strings';

/** A number to one decimal place, as the user's locale writes it. */
const tenths = (locale: string) =>
  new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** `bytes` as people read a size: in bytes, or in KiB to one decimal place. */
function size(bytes: number, strings: OwnStrings): string {
  if (bytes < 1024) {
    return strings.text('bytes', { size: bytes });
  }
  return strings.text('kibibytes', { size: tenths(strings.userLocale).format(bytes / 1024) });
}

/** Who sent a context: its app, and its instance when its metadata names one. */
function sender({ metadata }: InspectedContext): string {
  const { source } = metadata;
  if (typeof source !== 'object' || source === null) {
    return '';
  }
  const { appId, instanceId } = source as Record<string, unknown>;
  return [appId, instanceId].filter((part) => typeof part === 'string').join(' ');
}

/** Sets the text of `element`, unless it has it, which would clear what the user selected. */
function setText(element: HTMLElement, text: string): void {
  if (element.textContent !== text) {
    element.textContent = text;
  }
}

/** A context as drawn: its type, size and sender, and its JSON while it is open. */
class Drawn {
  readonly details = document.createElement('details');
  readonly #summary = element('summary');
  readonly #json = element('pre');
  readonly #strings: OwnStrings;
  #kept: InspectedContext | undefined;

  /** Opens the context when `open` has `key`, and keeps `key` in `open` while it is open. */
  constructor(open: Set<string>, key: string, strings: OwnStrings) {
    this.#strings = strings;
    this.details.append(this.#summary, this.#json);
    this.details.open = open.has(key);
    this.details.addEventListener('toggle', () => {
      if (this.details.open) {
        open.add(key);
        this.#fill();
      } else {
        open.delete(key);
      }
    });
  }

  /** Shows `kept`, the latest context of its channel and type. */
  update(kept: InspectedContext): void {
    this.#kept = kept;
    const sized = size(kept.bytes, this.#strings);
    const about = [kept.type, sized, sender(kept)].filter((part) => part !== '');
    setText(this.#summary, about.join(' · '));
    if (this.details.open) {
      this.#fill();
    }
  }

  #fill(): void {
    if (this.#kept !== undefined) {
      const { context } = this.#kept;
      if (context === null) {
        this.#json.removeAttribute('dir');
        setText(this.#json, this.#strings.text('noRoom'));
      } else {
        // JSON reads left to right, on a right-to-left page too.
        this.#json.dir = 'ltr';
        setText(this.#json, JSON.stringify(context, null, 2));
      }
    }
  }
}

/**
 * The channels and their contexts. They are drawn again when a channel comes or goes, or its
 * members or context types change; otherwise each context is updated where it is, so what the user
 * selected or focused stays.
 * A context's JSON shows once the user opens it, and stays open as the channels are drawn again.
 */
export class Channels {
  readonly #body: HTMLElement;
  readonly #strings: OwnStrings;
  /** The channels, their members and their context types, as drawn last. */
  #drawn: string | undefined;
  /** Each context drawn, by channel and type. */
  readonly #contexts = new Map<string, Drawn>();
  /** The contexts the user opened, by channel and type. */
  readonly #open = new Set<string>();

  constructor(body: HTMLElement, strings: OwnStrings) {
    this.#body = body;
    this.#strings = strings;
  }

  draw(channels: InspectedChannel[]): void {
    const kinds = channels.map(({ id, type, members, contexts }) => [
      id,
      type,
      members,
      contexts.map((kept) => kept.type),
    ]);
    const drawn = JSON.stringify(kinds);
    if (drawn !== this.#drawn) {
      this.#drawn = drawn;
      this.#contexts.clear();
      const rows = channels.map(({ id, type, members, contexts }) => {
        const kept = contexts.map((context) => this.#add(id, context.type));
        return [id, type, members.join(', '), kept.length === 0 ? '' : element('div', ...kept)];
      });
      const headings = texts(this.#strings, ['channel', 'kind', 'members', 'contexts']);
      this.#body.replaceChildren(table(headings, rows, this.#strings.text('noChannels')));
    }
    for (const { id, contexts } of channels) {
      for (const kept of contexts) {
        this.#contexts.get(`${id}\n${kept.type}`)?.update(kept);
      }
    }
  }

  #add(channel: string, contextType: string): HTMLElement {
    const key = `${channel}\n${contextType}`;
    const drawn = new Drawn(this.#open, key, this.#strings);
    this.#contexts.set(key, drawn);
    return drawn.details;
  }
}
