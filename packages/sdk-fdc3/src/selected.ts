/** What a copy of the selection holds, as the browser would make it. */
import type { KeptCopy } from '@qordia/protocol';

/** Elements whose children mean nothing without them. */
const HOLDERS = 'table, thead, tbody, tfoot, tr, ul, ol';

/** What is selected where the user copies in `at`, by its media type: empty when nothing is. */
export function selected(at: EventTarget): KeptCopy {
  if (at instanceof HTMLInputElement || at instanceof HTMLTextAreaElement) {
    return plain(at.type === 'password' ? '' : inField(at));
  }
  const selection = selectionAt(at);
  if (selection === null || selection.isCollapsed) {
    return {};
  }
  const holder = document.createElement('div');
  for (let i = 0; i < selection.rangeCount; i += 1) {
    holder.append(markup(selection.getRangeAt(i)));
  }
  return { ...plain(selection.toString()), 'text/html': holder.innerHTML };
}

function plain(text: string): KeptCopy {
  return text === '' ? {} : { 'text/plain': text };
}

function inField(field: HTMLInputElement | HTMLTextAreaElement): string {
  const { selectionStart: start, selectionEnd: end } = field;
  // Fields such as those for numbers do not say what is selected in them, but the page's selection
  // does.
  return start === null || end === null
    ? (getSelection()?.toString() ?? '')
    : field.value.slice(start, end);
}

/** The selection in the tree of `at`: Chromium gives one inside a shadow tree only by its root. */
function selectionAt(at: EventTarget): Selection | null {
  type Root = Node & { getSelection?: () => Selection | null };
  const root: Root = at instanceof Node ? at.getRootNode() : document;
  return root.getSelection?.() ?? getSelection();
}

/** What `range` holds, in the table or list it is part of, with addresses that work anywhere. */
function markup(range: Range): Node {
  let part: Element | DocumentFragment = range.cloneContents();
  for (const it of part.querySelectorAll('[href], [src]')) {
    for (const name of ['href', 'src']) {
      const address = it.getAttribute(name);
      if (address !== null && URL.canParse(address, document.baseURI)) {
        it.setAttribute(name, new URL(address, document.baseURI).href);
      }
    }
  }
  const { commonAncestorContainer: around } = range;
  let holder = around instanceof Element ? around : around.parentElement;
  while (holder?.matches(HOLDERS)) {
    const copy = holder.cloneNode(false) as Element;
    copy.append(part);
    part = copy;
    holder = holder.parentElement;
  }
  return part;
}
