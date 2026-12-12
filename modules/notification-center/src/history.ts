import type { NotificationAction, ShownNotification } from '@qordia/module';
import { button, closeButton, toast } from '@qordia/ui-kit';

import type { OwnStrings } from './strings';

/** How many notifications the history keeps. */
const KEPT = 50;

/** What a press of a notification's button does. */
export type Press = (notification: ShownNotification, action: NotificationAction) => void;

/**
 * The card of `notification`, which says it is `from` someone, and whose close, named from
 * `strings`, calls `onClose`.
 */
export function card(
  notification: ShownNotification,
  from: string,
  strings: OwnStrings,
  press: Press,
  onClose: () => void,
): HTMLElement {
  const { id, title, body } = notification;
  const actions = notification.actions.map((action) => ({
    title: action.title,
    onClick: () => {
      press(notification, action);
    },
  }));
  const made = toast({ from, title, body, actions, close: strings.text('close') }, onClose);
  made.dataset['id'] = id;
  return made;
}

/** What the user does in the history panel. */
export interface HistoryActions {
  readonly press: Press;
  /** Closed the panel, by its button or Escape. */
  readonly close: () => void;
  /** Closed one notification, or all of them. */
  readonly changed: () => void;
}

/** The notifications of this session, newest first, and the panel that shows them. */
export interface History {
  readonly panel: HTMLElement;
  /** Puts `notification` first, and forgets the oldest past fifty. */
  add(notification: ShownNotification): void;
  /** Forgets the notification `id`. The keyboard goes to the next one, if it was on this one. */
  remove(id: string): void;
}

/** The history panel's header: its heading, then `clear` and a close button that calls `close`. */
function header(strings: OwnStrings, clear: HTMLButtonElement, close: () => void): HTMLElement {
  const heading = document.createElement('h1');
  heading.className = 'q-heading';
  heading.textContent = strings.text('notifications');
  const made = document.createElement('header');
  made.append(heading, clear, closeButton(strings.text('close'), close));
  return made;
}

/** The history, its text and times in the locale of `strings`. */
export function createHistory(actions: HistoryActions, strings: OwnStrings): History {
  const time = new Intl.DateTimeFormat(strings.userLocale, { hour: '2-digit', minute: '2-digit' });
  const list = document.createElement('ol');
  const empty = document.createElement('p');
  empty.className = 'q-muted';
  empty.textContent = strings.text('noNotifications');
  const clear = button(strings.text('clearAll'), 'q-button', () => {
    list.replaceChildren();
    update();
    panel.focus();
    actions.changed();
  });
  const panel = document.createElement('section');
  panel.className = 'q-history';
  panel.tabIndex = -1;
  panel.setAttribute('aria-label', strings.text('notifications'));
  panel.append(header(strings, clear, actions.close), list, empty);
  panel.addEventListener('keydown', (event) => {
    if (event.key === 'Escape') {
      actions.close();
    }
  });
  const update = (): void => {
    const none = list.childElementCount === 0;
    empty.hidden = !none;
    clear.disabled = none;
  };
  update();
  const remove = (id: string): void => {
    const item = list.querySelector(`[data-id="${CSS.escape(id)}"]`)?.parentElement;
    if (!item) {
      return;
    }
    const next = item.nextElementSibling ?? item.previousElementSibling;
    const focused = item.contains(document.activeElement);
    item.remove();
    update();
    if (focused) {
      (next?.querySelector('button') ?? panel).focus();
    }
  };
  const add = (notification: ShownNotification): void => {
    const from = strings.text('sent', {
      app: notification.app.title,
      time: time.format(new Date()),
    });
    const item = document.createElement('li');
    item.append(
      card(notification, from, strings, actions.press, () => {
        remove(notification.id);
        actions.changed();
      }),
    );
    list.prepend(item);
    list.children.item(KEPT)?.remove();
    update();
  };
  return { panel, add, remove };
}
