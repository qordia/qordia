/** The list of the chats that are kept. */
import { button, closeButton } from '@qordia/ui-kit';

import type { Kept } from './chats';
import { el } from './dom';
import type { OwnStrings } from './strings';

export function drawKept(
  strings: OwnStrings,
  chats: Kept[],
  open: (chat: Kept) => void,
  remove: (chats: Kept[]) => void,
): HTMLElement[] {
  if (chats.length === 0) return [el('p', 'muted', strings.text('noChats'))];
  const time = new Intl.DateTimeFormat(strings.userLocale, {
    dateStyle: 'medium',
    timeStyle: 'short',
  });
  const rows = chats.map((chat) => {
    const { title, at } = chat;
    const row = button(title, 'q-flat', () => {
      open(chat);
    });
    row.append(el('small', '', time.format(at)));
    const gone = closeButton(strings.text('deleteChat', { title }), () => {
      remove([chat]);
    });
    return el('li', '', row, gone);
  });
  let sure = false;
  const all = button(strings.text('deleteAll'), 'q-button', () => {
    if (sure) remove(chats);
    sure = true;
    all.textContent = strings.text('deleteSure', { count: chats.length });
  });
  return [el('ul', 'kept', ...rows), all];
}
