// @vitest-environment happy-dom
import type { Allowance } from '@qordia/protocol';
import { beforeEach, describe, expect, it, vi } from 'vitest';

/** Runs the guard in this page. What it stops, no later run lets through. */
async function guard(print: Allowance, download: Allowance): Promise<void> {
  vi.resetModules();
  vi.stubGlobal('QORDIA_GUARD', { print, download, clipboard: 'allow', notice: null });
  await import('./guard');
}

/** A file handle, which is in the page's own storage or a file of the user's. */
class Handle {
  constructor(readonly own: boolean) {}
  createWritable(): Promise<string> {
    return Promise.resolve('written');
  }
}

/** What the last drag holds. */
let dragged: DataTransfer;

/** Whether the browser may do what it does on an event `type` at the element `selector` finds. */
function goesAhead(type: string, selector: string): boolean {
  dragged = new DataTransfer();
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.assign(event, { dataTransfer: dragged });
  return document.querySelector(selector)?.dispatchEvent(event) ?? false;
}

const print = vi.fn();
const execCommand = vi.fn(() => true);
const page: { execCommand: (command: string) => boolean } = document;

beforeEach(() => {
  document.body.innerHTML = '<p>text</p><div draggable="true"><img draggable="true"></div>';
  window.print = print;
  page.execCommand = execCommand;
  vi.stubGlobal('FileSystemFileHandle', Handle);
  const resolve = ({ own }: Handle) => Promise.resolve(own ? ['file'] : null);
  vi.stubGlobal('navigator', { storage: { getDirectory: () => Promise.resolve({ resolve }) } });
});

describe('the guard', () => {
  it('leaves alone what the user may do', async () => {
    await guard('allow', 'allow');
    window.print();
    expect(print).toHaveBeenCalledOnce();
    expect(goesAhead('dragstart', 'p')).toBe(true);
  });

  it('stops printing, saving and dragging things out, but not dragging what the page moves', async () => {
    await guard('block', 'block');
    print.mockClear();
    window.print();
    expect(print).not.toHaveBeenCalled();
    expect(page.execCommand('Print')).toBe(false);
    expect(execCommand).not.toHaveBeenCalled();
    expect(page.execCommand('copy')).toBe(true);
    const pickers = window as unknown as Record<string, () => Promise<unknown>>;
    for (const picker of ['showSaveFilePicker', 'showDirectoryPicker']) {
      await expect(pickers[picker]?.()).rejects.toThrow('The desk lets no one save files here.');
    }
    await expect(new Handle(true).createWritable()).resolves.toBe('written');
    await expect(new Handle(false).createWritable()).rejects.toThrow('The desk lets no one');
    expect(goesAhead('dragstart', 'p')).toBe(false);
    expect(goesAhead('dragstart', 'div')).toBe(true);
    expect(goesAhead('dragstart', 'img')).toBe(false);

    const given = { 'application/x-card': '7', 'text/plain': 'ACME', DownloadURL: 'a:b:c' };
    document.querySelector('div')?.addEventListener('dragstart', (event) => {
      for (const [type, value] of Object.entries(given)) event.dataTransfer?.setData(type, value);
    });
    goesAhead('dragstart', 'div');
    expect(dragged.types).toEqual(['application/x-card']);
  });

  it("stops the browser's menu once the page has had its turn", async () => {
    await guard('block', 'allow');
    const menu = vi.fn((event: Event) => event.defaultPrevented);
    document.querySelector('p')?.addEventListener('contextmenu', menu);
    expect(goesAhead('contextmenu', 'p')).toBe(false);
    expect(menu).toHaveReturnedWith(false);
  });
});
