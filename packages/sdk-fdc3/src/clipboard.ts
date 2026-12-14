/**
 * The guard's part about copies that may not leave the desk. They go to the runtime, and the system's
 * clipboard gets a notice in their place. Where the user pastes that notice, the page gets the copy,
 * if the runtime lets its app have it.
 */
import type { Connection, KeptCopy } from '@qordia/protocol';
import { connectionOf } from '@qordia/protocol';

import { selected } from './selected';

const PLAIN = 'text/plain';

/** The events this script sends the page, which it must not catch again. */
const replayed = new WeakSet<Event>();

/**
 * Has the runtime keep what the user copies, with `notice` on the system's clipboard in its place.
 * With null, and in a frame of another site than the window's page, the user cannot copy.
 */
export function guardCopies(notice: string | null): void {
  const copies = (event: ClipboardEvent): void => {
    if (!replayed.has(event)) {
      stop(event);
      const connection = connectionOf(window.top);
      if (notice !== null && connection !== undefined) {
        void copied(event, notice, connection);
      }
    }
  };
  addEventListener('copy', copies, true);
  addEventListener('cut', copies, true);
  if (typeof Clipboard === 'function') {
    guardWrites(Clipboard.prototype, notice);
  }
}

/** Gives the page what the runtime keeps where the user, or the page, pastes `notice`. */
export function guardPastes(notice: string): void {
  const pastes = (event: ClipboardEvent): void => {
    if (!replayed.has(event) && event.clipboardData?.getData(PLAIN) === notice) {
      stop(event);
      void pasted(target(event), notice);
    }
  };
  addEventListener('paste', pastes, true);
  if (typeof Clipboard === 'function') {
    guardReads(Clipboard.prototype, notice);
  }
}

async function copied(
  event: ClipboardEvent,
  notice: string,
  connection: Connection,
): Promise<void> {
  // The page hears of it first, as it may have its own idea of what is copied.
  const given = new DataTransfer();
  const at = target(event);
  const handled = replay(event.type, at, given);
  const copy = handled ? contents(given) : selected(at);
  if (isEmpty(copy)) {
    return;
  }
  event.clipboardData?.setData(PLAIN, notice);
  try {
    await connection.invoke('keep_copy', { copy });
  } catch (error) {
    console.error('Qordia: the desk did not keep the copy', error);
    return;
  }
  // Only now, so that nothing is lost, and only if it is still what the user has selected.
  const cuts = event.type === 'cut' && !handled;
  if (cuts && JSON.stringify(selected(at)) === JSON.stringify(copy)) {
    edit('delete');
  }
}

async function pasted(at: EventTarget, notice: string): Promise<void> {
  const { activeElement } = document;
  const copy = await kept(notice);
  const data = new DataTransfer();
  for (const [type, value] of Object.entries(copy)) {
    data.setData(type, value);
  }
  const handled = replay('paste', at, data);
  // Its text only: HTML from another app may hold scripts, which a browser takes out as it pastes.
  const text = copy[PLAIN] ?? '';
  if (!handled && text !== '' && document.activeElement === activeElement) {
    edit('insertText', text);
  }
}

/** The calls a page copies and reads with, which take the clipboard as `this`. */
interface Calls {
  writeText: (this: Clipboard, text: string) => Promise<void>;
  write: (this: Clipboard, items: ClipboardItem[]) => Promise<void>;
  readText: (this: Clipboard) => Promise<string>;
  read: (this: Clipboard) => Promise<ClipboardItem[]>;
}

function guardWrites(calls: Calls, notice: string | null): void {
  // Read here, as the page's scripts may change it later.
  const { writeText } = calls;
  const write = async (clipboard: Clipboard, copy: KeptCopy): Promise<void> => {
    const connection = connectionOf(window.top);
    if (notice === null || connection === undefined || isEmpty(copy)) {
      throw new DOMException('The desk does not let this be copied here.', 'NotAllowedError');
    }
    // First, as it fails where the page may not copy at all.
    await writeText.call(clipboard, notice);
    await connection.invoke('keep_copy', { copy });
  };
  calls.writeText = function (text: unknown) {
    return write(this, { [PLAIN]: String(text) });
  };
  calls.write = async function (items) {
    const copy: KeptCopy = {};
    for (const item of items) {
      for (const type of item.types.filter((it) => it.startsWith('text/'))) {
        copy[type] = await (await item.getType(type)).text();
      }
    }
    await write(this, copy);
  };
}

function guardReads(calls: Calls, notice: string): void {
  const { read, readText } = calls;
  const text = async (): Promise<string> => (await kept(notice))[PLAIN] ?? '';
  calls.readText = async function () {
    const found = await readText.call(this);
    return found === notice ? text() : found;
  };
  calls.read = async function () {
    const items = await read.call(this);
    const item = items.find(({ types }) => types.includes(PLAIN));
    if (item === undefined || (await (await item.getType(PLAIN)).text()) !== notice) {
      return items;
    }
    return [new ClipboardItem({ [PLAIN]: new Blob([await text()], { type: PLAIN }) })];
  };
}

/** What the desk keeps that this app may have, or `notice` when that is nothing. */
async function kept(notice: string): Promise<KeptCopy> {
  const copy = await connectionOf(window.top)
    ?.invoke<KeptCopy | null>('kept_copy')
    .catch(() => null);
  return copy ?? { [PLAIN]: notice };
}

/** The text `data` holds, by its media type. */
function contents(data: DataTransfer): KeptCopy {
  const given = data.types.map((type) => [type, data.getData(type)] as const);
  return Object.fromEntries(given.filter(([, value]) => value !== ''));
}

function isEmpty(copy: KeptCopy): boolean {
  return Object.keys(copy).length === 0;
}

/** The element `event` is about, in a shadow tree or not. */
function target(event: Event): EventTarget {
  return event.composedPath()[0] ?? document;
}

/** Sends `at` an event of this script's own, with `data`, and gives whether the page handled it. */
function replay(type: string, at: EventTarget, data: DataTransfer): boolean {
  const event = new ClipboardEvent(type, {
    clipboardData: data,
    bubbles: true,
    cancelable: true,
    composed: true,
  });
  replayed.add(event);
  return !at.dispatchEvent(event);
}

/** Keeps `event` from the page and from the browser. */
function stop(event: Event): void {
  event.preventDefault();
  event.stopImmediatePropagation();
}

/** Edits where the caret is, as the browser would: the page hears of it, and the user can undo it. */
function edit(command: 'delete' | 'insertText', value?: string): void {
  // Deprecated, but nothing else edits so.
  // eslint-disable-next-line @typescript-eslint/no-deprecated
  document.execCommand(command, false, value);
}
