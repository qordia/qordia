import type { Channel } from '@finos/fdc3-standard';
import type { WindowInfo } from '@qordia/module';

import { onChannel, paint } from './channels';
import { group, labelled, relabel, strokes } from './parts';
import type { OwnStrings } from './strings';

/** A pin, and one struck out. */
export const PIN = 'M8 3h8M10 3v6l-4 5h12l-4-5V3M12 14v7';
const UNPIN = `${PIN}M4 4l16 16`;

/** An app as the dock shows it. */
export interface ShownApp {
  appId: string;
  title: string;
  /** Its windows, or none if the dock shows none. */
  windows: readonly WindowInfo[];
  /** Whether the user pinned it; `undefined` when they cannot. */
  pinned: boolean | undefined;
  /** Whether its windows, and the button that pins it, show beside its button. */
  expanded: boolean;
  /** Why it cannot start on this computer, if the desk knows. */
  unavailable: string | undefined;
}

/** What goes beside an app's button, by window, and what its buttons do. */
export interface RowParts {
  /** Brings the window to the front. */
  focus: (window: WindowInfo) => void;
  /** Opens another window of the app; `undefined` when the dock may not. */
  another: ((appId: string) => void) | undefined;
  /** Pins the app, or takes its pin out. */
  pin: (appId: string, pinned: boolean) => void;
  /** The channel picker of the window, called `name`, if the dock shows those. */
  picker: (window: WindowInfo, name: string) => HTMLElement[];
  /** The channel to show on the window's own button, if it is on one and has no picker. */
  badge: (window: WindowInfo) => Channel | undefined;
}

/**
 * Has `button`, of the app `app`, say whether that is open, by name and by the line under it, or why it
 * cannot start here.
 */
export function mark(strings: OwnStrings, button: HTMLElement, app: ShownApp): void {
  const { title, windows, unavailable } = app;
  const count = windows.length;
  button.toggleAttribute('data-unavailable', unavailable !== undefined);
  const [open, name] =
    count > 1
      ? ['several', strings.text('appWindows', { app: title, count })]
      : count === 1
        ? ['one', strings.text('appOpen', { app: title })]
        : unavailable === undefined
          ? ['none', title]
          : ['none', strings.text('appUnavailable', { app: title, reason: unavailable })];
  button.dataset['open'] = open;
  relabel(button, name);
}

/** Has `button`, of the app `app`, say whether its windows show beside it, where they can. */
export function markExpanded(button: HTMLElement, { windows, expanded }: ShownApp): void {
  if (windows.length > 1 || expanded) {
    button.setAttribute('aria-expanded', String(expanded));
  } else {
    button.removeAttribute('aria-expanded');
  }
}

/**
 * The windows of an app, each a button with its number, one that opens another if it has any, and one
 * that pins the app. Each button's `data-key` finds it again after the dock redraws.
 */
export function windowRow(
  strings: OwnStrings,
  { appId, title: app, windows, pinned }: ShownApp,
  { focus, another, pin, picker, badge }: RowParts,
): HTMLElement {
  const label = windows.length > 0 ? strings.text('windowsOf', { app }) : app;
  const row = group(label, 'q-dock-windows');
  for (const [at, window] of windows.entries()) {
    const name = strings.text('windowOfApp', { app, number: at + 1 });
    const channel = badge(window);
    const named = channel === undefined ? name : onChannel(strings, name, channel);
    const made = inRow(String(at + 1), named, `${window.instanceId} window`, () => {
      focus(window);
    });
    if (channel !== undefined) {
      const shown = document.createElement('span');
      shown.className = 'q-dock-badge';
      paint(shown, channel);
      made.append(shown);
    }
    row.append(made, ...picker(window, name));
  }
  if (another !== undefined && windows.length > 0) {
    const open = (): void => {
      another(appId);
    };
    row.append(inRow('+', strings.text('newWindow', { app }), `${appId} new`, open));
  }
  if (pinned !== undefined) {
    const turn = (): void => {
      pin(appId, !pinned);
    };
    const does = strings.text(pinned ? 'unpin' : 'pin', { app });
    row.append(inRow(strokes(pinned ? UNPIN : PIN), does, `${appId} pin`, turn));
  }
  return row;
}

/** A square button that shows `face`, named `label`, with the `data-key` `key`. */
function inRow(face: string | Element, label: string, key: string, onClick: () => void) {
  const made = labelled('q-flat q-dock-tile', label, onClick);
  made.append(face);
  made.dataset['key'] = key;
  return made;
}
