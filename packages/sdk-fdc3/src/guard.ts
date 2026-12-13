/**
 * The script the runtime injects into every frame of a window whose pages its user may not print, or
 * save files from, before the pages' own scripts. The runtime defines `QORDIA_GUARD`, what the user
 * may do, in a function scope around it. It stops what a user does, not a page that means harm, which
 * can send what it shows to its own server. See docs/data-protection.md.
 */
import type { Allowance } from '@qordia/protocol';

declare const QORDIA_GUARD: { print: Allowance; download: Allowance };

// The browser's own menu prints and saves. After the page's listeners, as a menu of the page's own
// may not show once the event is prevented.
addEventListener('contextmenu', (event) => {
  event.preventDefault();
});
if (QORDIA_GUARD.print === 'block') {
  window.print = () => undefined;
  // Deprecated, but it still prints.
  type Run = (command: string, showUi?: boolean, value?: string) => boolean;
  const page: { execCommand: Run } = document;
  const execCommand = page.execCommand.bind(document);
  page.execCommand = (command, ...rest) =>
    command.toLowerCase() !== 'print' && execCommand(command, ...rest);
}
if (QORDIA_GUARD.download === 'block') {
  // The runtime stops downloads. These write files of the user's choice, and what is dragged to a
  // folder becomes a file there.
  Object.assign(window, { showSaveFilePicker: refuse, showDirectoryPicker: refuse });
  addEventListener('dragstart', dragged, true);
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
 * drag, such as a card on a board, still moves.
 */
function dragged(event: DragEvent): void {
  const [source] = event.composedPath();
  const ofPage = source instanceof HTMLElement && source.getAttribute('draggable') === 'true';
  // An image becomes a file even so.
  if (!ofPage || source instanceof HTMLImageElement) {
    event.preventDefault();
  }
}
