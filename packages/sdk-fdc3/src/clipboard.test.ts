// @vitest-environment happy-dom
import type { KeptCopy } from '@qordia/protocol';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { guardCopies, guardPastes } from './clipboard';

const NOTICE = 'What you copied in Test Desk cannot be pasted here.';
const [PLAIN, HTML] = ['text/plain', 'text/html'] as const;
const COPY: KeptCopy = { [PLAIN]: 'ACME 42', [HTML]: 'ACME <b>42</b>' };

/** What the desk keeps, as the runtime does. */
let kept: KeptCopy | null;
/** What the system's clipboard holds for a page that reads or writes it itself. */
let system: string;
const execCommand = vi.fn();
const invoke = vi.fn((command: string, args?: { copy: KeptCopy }) => {
  if (command === 'keep_copy') {
    kept = args?.copy ?? null;
  }
  return Promise.resolve(command === 'kept_copy' ? kept : null);
});

class SystemClipboard {
  writeText(text: string): Promise<void> {
    system = text;
    return Promise.resolve();
  }
  write(items: Item[]): Promise<void> {
    return Promise.reject(new Error(`the guard let ${String(items.length)} items through`));
  }
  readText(): Promise<string> {
    return Promise.resolve(system);
  }
  read(): Promise<Item[]> {
    return Promise.resolve([new Item({ 'text/plain': new Blob([system]) })]);
  }
}

class Item {
  readonly types: string[];
  constructor(private readonly parts: Record<string, Blob>) {
    this.types = Object.keys(parts);
  }
  getType(type: string): Promise<Blob> {
    return Promise.resolve(this.parts[type] ?? new Blob());
  }
}

/** Takes the guard's listeners away after each test. */
let guarded: AbortController;

beforeEach(() => {
  [kept, system] = [null, 'from another program'];
  guarded = new AbortController();
  const listen = window.addEventListener.bind(window);
  vi.spyOn(window, 'addEventListener').mockImplementation(
    (type: string, listener: EventListenerOrEventListenerObject) => {
      listen(type, listener, { capture: true, signal: guarded.signal });
    },
  );
  vi.stubGlobal('__QORDIA__', { invoke });
  vi.stubGlobal('Clipboard', class extends SystemClipboard {});
  vi.stubGlobal('ClipboardItem', Item);
  Object.assign(document, { execCommand });
  document.body.innerHTML = '<p>ACME <b>42</b></p><input value="ACME 42">';
});

afterEach(() => {
  guarded.abort();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  invoke.mockClear();
  execCommand.mockClear();
});

/** The user's `type` in the element `selector` finds: the system's clipboard, `text` before it. */
function act(type: string, selector: string, text = ''): DataTransfer {
  const clipboardData = new DataTransfer();
  clipboardData.setData('text/plain', text);
  const event = new ClipboardEvent(type, { clipboardData, bubbles: true, cancelable: true });
  find(selector).dispatchEvent(event);
  return clipboardData;
}

function find(selector: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(selector);
  if (found === null) {
    throw new Error(`no ${selector}`);
  }
  return found;
}

function select(selector: string): void {
  getSelection()?.selectAllChildren(find(selector));
}

/** The page's clipboard, made after the guard. */
function clipboard(): SystemClipboard {
  return new (Clipboard as unknown as typeof SystemClipboard)();
}

describe('a copy that stays in the desk', () => {
  it('goes to the runtime, and a notice to the clipboard', () => {
    guardCopies(NOTICE);
    select('p');
    expect(act('copy', 'p').getData('text/plain')).toBe(NOTICE);
    expect(kept).toEqual(COPY);
  });

  it('keeps the table around its rows, and addresses that work anywhere', () => {
    guardCopies(NOTICE);
    document.body.innerHTML =
      '<table><tbody><tr><td><a href="/orders/1">1</a></td></tr><tr><td>2</td></tr></tbody></table>';
    select('tbody');
    act('copy', 'td');
    const address = new URL('/orders/1', document.baseURI).href;
    expect(kept?.[HTML]).toBe(
      `<table><tbody><tr><td><a href="${address}">1</a></td></tr><tr><td>2</td></tr></tbody></table>`,
    );
  });

  it('is what the page says, where it has its own idea of what is copied', () => {
    guardCopies(NOTICE);
    document.body.addEventListener(
      'copy',
      (event) => {
        event.preventDefault();
        event.clipboardData?.setData('application/x-card', 'row 7');
      },
      { once: true },
    );
    expect(act('copy', 'p').getData('text/plain')).toBe(NOTICE);
    expect(kept).toEqual({ 'application/x-card': 'row 7' });
  });

  it('is the selected part of a text field, but never a password', () => {
    guardCopies(NOTICE);
    const field = find('input') as HTMLInputElement;
    field.setSelectionRange(0, 4);
    act('copy', 'input');
    expect(kept).toEqual({ [PLAIN]: 'ACME' });
    kept = null;
    field.type = 'password';
    act('copy', 'input');
    expect(kept).toBeNull();
  });

  it.each([
    ['the desk lets no one copy', null],
    ["the window's page is of another site", NOTICE],
  ])('is not made where %s', async (_, notice) => {
    if (notice !== null) {
      vi.stubGlobal('__QORDIA__', undefined);
    }
    guardCopies(notice);
    select('p');
    expect(act('copy', 'p').getData('text/plain')).toBe('');
    await expect(clipboard().writeText('ACME 42')).rejects.toThrow('The desk does not let this');
    expect([kept, system]).toEqual([null, 'from another program']);
  });
});

describe('a cut', () => {
  it('takes the text once the desk has it', async () => {
    guardCopies(NOTICE);
    select('p');
    act('cut', 'p');
    expect(execCommand).not.toHaveBeenCalled();
    await vi.waitFor(() => {
      expect(execCommand).toHaveBeenCalledWith('delete', false, undefined);
    });
  });

  it('takes nothing the desk did not keep, or that is no longer selected', async () => {
    guardCopies(NOTICE);
    const error = vi.spyOn(console, 'error').mockReturnValue();
    invoke.mockRejectedValueOnce(new Error('it is too large'));
    select('p');
    act('cut', 'p');
    await vi.waitFor(() => {
      expect(error).toHaveBeenCalledOnce();
    });
    act('cut', 'p');
    getSelection()?.removeAllRanges();
    await new Promise((done) => setTimeout(done));
    expect(kept).toEqual(COPY);
    expect(execCommand).not.toHaveBeenCalled();
  });
});

describe('a paste of the notice', () => {
  it('gives the page the copy, as a paste of its own', async () => {
    guardPastes(NOTICE);
    kept = COPY;
    const given = new Promise((resolve) => {
      find('p').addEventListener('paste', (event) => {
        event.preventDefault();
        const data = event.clipboardData;
        resolve([data?.getData('text/plain'), data?.getData('text/html')]);
      });
    });
    act('paste', 'p', NOTICE);
    expect(await given).toEqual([COPY[PLAIN], COPY[HTML]]);
    expect(execCommand).not.toHaveBeenCalled();
  });

  it.each([
    ['the text of the copy', COPY, COPY[PLAIN]],
    ['the notice, where the copy may not go', null, NOTICE],
  ])('puts in %s', async (_, copy, text) => {
    guardPastes(NOTICE);
    kept = copy;
    act('paste', 'input', NOTICE);
    await vi.waitFor(() => {
      expect(execCommand).toHaveBeenCalledWith('insertText', false, text);
    });
  });

  it('puts in nothing once the user has gone to another field, or where there is no text', async () => {
    guardPastes(NOTICE);
    const answered = async () => {
      await vi.waitFor(() => {
        expect(invoke).toHaveResolved();
      });
      await new Promise((done) => setTimeout(done));
      invoke.mockClear();
    };
    kept = COPY;
    act('paste', 'input', NOTICE);
    find('input').focus();
    await answered();
    kept = { [HTML]: '<img src="logo.png">' };
    act('paste', 'input', NOTICE);
    await answered();
    expect(execCommand).not.toHaveBeenCalled();
  });

  it('leaves every other paste to the browser', () => {
    guardPastes(NOTICE);
    const paste = vi.fn();
    find('p').addEventListener('paste', paste);
    act('paste', 'p', 'from another program');
    expect(paste).toHaveBeenCalledOnce();
    expect(invoke).not.toHaveBeenCalled();
  });
});

describe('the clipboard a page uses itself', () => {
  it('keeps in the desk what the page copies', async () => {
    guardCopies(NOTICE);
    await clipboard().writeText('ACME 42');
    expect([kept, system]).toEqual([{ [PLAIN]: 'ACME 42' }, NOTICE]);
    const item = new Item({
      'text/plain': new Blob(['ACME 42']),
      'text/html': new Blob(['ACME <b>42</b>']),
    });
    await clipboard().write([item]);
    expect(kept).toEqual(COPY);
    const image = new Item({ 'image/png': new Blob(['']) });
    await expect(clipboard().write([image])).rejects.toThrow('The desk');
  });

  it('gives the page the copy where it finds the notice', async () => {
    guardPastes(NOTICE);
    kept = COPY;
    const text = async () => {
      const [item] = await clipboard().read();
      return [await clipboard().readText(), await (await item?.getType('text/plain'))?.text()];
    };
    expect(await text()).toEqual([system, system]);
    system = NOTICE;
    expect(await text()).toEqual([COPY[PLAIN], COPY[PLAIN]]);
  });
});
