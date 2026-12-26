import type { Channel } from '@finos/fdc3-standard';
import type { WindowInfo } from '@qordia/module';

import { onChannel, paint } from './channels';
import { group, labelled } from './parts';
import type { OwnStrings } from './strings';

/** An app as the dock shows it. */
export interface ShownApp {
  appId: string;
  title: string;
  /** Its windows, or none if the dock shows none. */
  windows: readonly WindowInfo[];
  /** Whether those show beside its button. */
  expanded: boolean;
}

/** What goes beside an app's button, by window, and what its buttons do. */
export interface RowParts {
  /** Brings the window to the front. */
  focus: (window: WindowInfo) => void;
  /** Opens another window of the app; `undefined` when the dock may not. */
  another: ((appId: string) => void) | undefined;
  /** The channel picker of the window, called `name`, if the dock shows those. */
  picker: (window: WindowInfo, name: string) => HTMLElement[];
  /** The channel to show on the window's own button, if it is on one and has no picker. */
  badge: (window: WindowInfo) => Channel | undefined;
}

/** Has `button`, of the app `app`, say whether that is open, by name and by the line under it. */
export function mark(strings: OwnStrings, button: HTMLElement, app: ShownApp): void {
  const { title, windows, expanded } = app;
  const count = windows.length;
  const [open, name] =
    count > 1
      ? ['several', strings.text('appWindows', { app: title, count })]
      : count === 1
        ? ['one', strings.text('appOpen', { app: title })]
        : ['none', title];
  button.dataset['open'] = open;
  button.title = name;
  button.setAttribute('aria-label', name);
  if (count > 1 || expanded) {
    button.setAttribute('aria-expanded', String(expanded));
  } else {
    button.removeAttribute('aria-expanded');
  }
}

/**
 * The windows of an app, each a button with its number, and one that opens another. Each button's
 * `data-key` finds it again after the dock redraws.
 */
export function windowRow(
  strings: OwnStrings,
  { appId, title: app, windows }: ShownApp,
  { focus, another, picker, badge }: RowParts,
): HTMLElement {
  const row = group(strings.text('windowsOf', { app }), 'q-dock-windows');
  for (const [at, window] of windows.entries()) {
    const name = strings.text('windowOfApp', { app, number: at + 1 });
    const channel = badge(window);
    const label = channel === undefined ? name : onChannel(strings, name, channel);
    const made = numbered(String(at + 1), label, `${window.instanceId} window`, () => {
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
  if (another !== undefined) {
    const open = (): void => {
      another(appId);
    };
    row.append(numbered('+', strings.text('newWindow', { app }), `${appId} new`, open));
  }
  return row;
}

/** A square button that shows `text`, named `label`, with the `data-key` `key`. */
function numbered(text: string, label: string, key: string, onClick: () => void) {
  const made = labelled('q-flat q-dock-tile', label, onClick);
  made.textContent = text;
  made.dataset['key'] = key;
  return made;
}
