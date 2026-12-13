/**
 * The script the runtime injects into every frame of a window whose pages its user may not print, save
 * files from or copy from freely, or where they may paste a copy that stays in the desk, before the
 * pages' own scripts. The runtime defines `QORDIA_GUARD` in a function scope around it. It stops what a
 * user does, not a page that means harm, which can send what it shows to its own server. See
 * docs/data-protection.md.
 */
import type { Allowance, ClipboardReach } from '@qordia/protocol';

import { guardCopies, guardPastes } from './clipboard';

declare const QORDIA_GUARD: {
  /** Whether the window keeps the browser's own menu, which prints, saves and copies. */
  menu: boolean;
  print: Allowance;
  download: Allowance;
  clipboard: ClipboardReach;
  /** What the system's clipboard holds in place of a copy that stays in the desk, if any does. */
  notice: string | null;
};

const { menu, print, download, clipboard, notice } = QORDIA_GUARD;
if (!menu) {
  // After the page's listeners, as a menu of the page's own may not show once the event is prevented.
  addEventListener('contextmenu', (event) => {
    event.preventDefault();
  });
}
if (download === 'block' || clipboard !== 'allow') {
  // What is dragged to a folder becomes a file there, and to another program, a copy.
  addEventListener('dragstart', dragged, true);
}
if (clipboard !== 'allow') {
  guardCopies(clipboard === 'block' ? null : notice);
}
if (notice !== null) {
  guardPastes(notice);
}
if (print === 'block') {
  window.print = () => undefined;
  // Deprecated, but it still prints.
  type Run = (command: string, showUi?: boolean, value?: string) => boolean;
  const page: { execCommand: Run } = document;
  const execCommand = page.execCommand.bind(document);
  page.execCommand = (command, ...rest) =>
    command.toLowerCase() !== 'print' && execCommand(command, ...rest);
}
if (download === 'block') {
  // The runtime stops downloads. These write files of the user's choice.
  Object.assign(window, { showSaveFilePicker: refuse, showDirectoryPicker: refuse });
  if (typeof FileSystemFileHandle === 'function') {
    guardFiles();
  }
}

function refuse(): Promise<never> {
  return Promise.reject(
    new DOMException('The desk lets no one save files here.', 'NotAllowedError'),
  );
}

/** Stops the page writing to a file of the user's that it opened, but not to storage of its own. */
function guardFiles(): void {
  type Write = (this: FileSystemFileHandle, options?: object) => Promise<unknown>;
  const handles: { createWritable: Write } = FileSystemFileHandle.prototype;
  const { createWritable } = handles;
  handles.createWritable = async function (options) {
    const own = await navigator.storage.getDirectory();
    return (await own.resolve(this)) === null ? refuse() : createWritable.call(this, options);
  };
}

/**
 * Stops the user dragging text, a link or an image out of the window. What the page itself lets them
 * drag, such as a card on a board, still moves, but with nothing that other programs take.
 */
function dragged(event: DragEvent): void {
  const [source] = event.composedPath();
  const ofPage = source instanceof HTMLElement && source.getAttribute('draggable') === 'true';
  // An image becomes a file even so.
  if (!ofPage || source instanceof HTMLImageElement) {
    event.preventDefault();
    return;
  }
  const { dataTransfer: data } = event;
  if (data !== null) {
    const setData = data.setData.bind(data);
    data.setData = (type, value) => {
      // `DownloadURL` becomes a file, and `text` and `url` are old names of two of the others.
      if (!/^(text|url|downloadurl)/i.test(type)) {
        setData(type, value);
      }
    };
  }
}
