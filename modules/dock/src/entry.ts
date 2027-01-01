import type { Channel } from '@finos/fdc3-standard';
import type { WindowInfo } from '@qordia/module';

import { onChannel, paint } from './channels';
import { group, labelled, relabel, sign, strokes } from './parts';
import { type Running, isWindow } from './shown';
import type { OwnStrings } from './strings';

/** A pin, and one struck out. */
export const PIN = 'M8 3h8M10 3v6l-4 5h12l-4-5V3M12 14v7';
const UNPIN = `${PIN}M4 4l16 16`;

/** The strings that say what an app has open. */
const WINDOWS = {
  several: 'appWindows',
  all: 'windowsOf',
  each: 'windowOfApp',
  another: 'newWindow',
} as const;
const PROGRAMS = {
  several: 'appPrograms',
  all: 'programsOf',
  each: 'programOfApp',
  another: 'openApp',
} as const;
const wordsFor = ([first]: readonly Running[]) =>
  first === undefined || isWindow(first) ? WINDOWS : PROGRAMS;

/** An app as the dock shows it. */
export interface ShownApp {
  appId: string;
  title: string;
  /** Whether the dock may open it. */
  opens: boolean;
  /** Its windows or programs, or none if the dock shows none. */
  windows: readonly Running[];
  /** Whether the user pinned it; `undefined` when they cannot. */
  pinned: boolean | undefined;
  /** Whether its windows, and the button that pins it, show beside its button. */
  expanded: boolean;
  /** Why it cannot start on this computer, if the desk knows. */
  unavailable: string | undefined;
}

/** What goes beside an app's button, by window or program, and what its buttons do. */
export interface RowParts {
  /** Brings the window to the front. */
  focus: (window: WindowInfo) => void;
  /** Opens the app once more. */
  another: (appId: string) => void;
  /** Pins the app, or takes its pin out. */
  pin: (appId: string, pinned: boolean) => void;
  /** The channel picker of the window or program called `name`, if the dock shows those. */
  picker: (running: Running, name: string) => HTMLElement[];
  /** The channel to show where it has no picker, if it is on one. */
  badge: (running: Running) => Channel | undefined;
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
      ? ['several', strings.text(wordsFor(windows).several, { app: title, count })]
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
 * The windows of an app, each a button with its number, or its programs, which the dock cannot bring to
 * the front, one that opens another if it has any, and one that pins the app. Each button's `data-key`
 * finds it again after the dock redraws.
 */
export function windowRow(
  strings: OwnStrings,
  { appId, title: app, opens, windows, pinned }: ShownApp,
  parts: RowParts,
): HTMLElement {
  const words = wordsFor(windows);
  const label = windows.length > 0 ? strings.text(words.all, { app }) : app;
  const row = group(label, 'q-dock-windows');
  for (const [at, running] of windows.entries()) {
    const name = strings.text(words.each, { app, number: at + 1 });
    row.append(numbered(strings, running, at + 1, name, parts), ...parts.picker(running, name));
  }
  if (opens && windows.length > 0) {
    const open = (): void => {
      parts.another(appId);
    };
    row.append(inRow('+', strings.text(words.another, { app }), `${appId} new`, open));
  }
  if (pinned !== undefined) {
    const turn = (): void => {
      parts.pin(appId, !pinned);
    };
    const does = strings.text(pinned ? 'unpin' : 'pin', { app });
    row.append(inRow(strokes(pinned ? UNPIN : PIN), does, `${appId} pin`, turn));
  }
  return row;
}

/** What shows the `number` of a window or program called `name`, and the channel that it is on. */
function numbered(
  strings: OwnStrings,
  running: Running,
  number: number,
  name: string,
  { focus, badge }: RowParts,
): HTMLElement {
  const channel = badge(running);
  const named = channel === undefined ? name : onChannel(strings, name, channel);
  const made = isWindow(running)
    ? inRow(String(number), named, `${running.instanceId} window`, () => {
        focus(running);
      })
    : sign('q-dock-tile', named);
  if (!isWindow(running)) {
    made.append(String(number));
  }
  if (channel !== undefined) {
    const shown = document.createElement('span');
    shown.className = 'q-dock-badge';
    paint(shown, channel);
    made.append(shown);
  }
  return made;
}

/** A square button that shows `face`, named `label`, with the `data-key` `key`. */
function inRow(face: string | Element, label: string, key: string, onClick: () => void) {
  const made = labelled('q-flat q-dock-tile', label, onClick);
  made.append(face);
  made.dataset['key'] = key;
  return made;
}
