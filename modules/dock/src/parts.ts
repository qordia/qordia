import type { Channel, Icon } from '@finos/fdc3-standard';
import type { Position, WindowInfo } from '@qordia/module';
import { button, tokenVar } from '@qordia/ui-kit';

import { AWAY, type Edge } from './place';
import type { OwnStrings } from './strings';

const border = tokenVar('color.border');
/** A group of the dock that shows, after another that does. */
const later = '.q-dock-group:not([hidden], :empty) ~ .q-dock-group';

export const CSS = `
main {
  /* The tiles fill the dock's thickness but for its padding and a little room. */
  --dock-thick: 52px;
  --dock-tile: calc(var(--dock-thick) - 16px);
  --dock-icon: calc(var(--dock-tile) * 2 / 3);
  display: flex;
  align-items: center;
  gap: 4px;
  box-sizing: border-box;
  width: 100vw;
  height: 100vh;
  padding: 6px;
  overflow: auto;
  scrollbar-width: thin;
}
main.q-dock-side { flex-direction: column; }
.q-dock-group { display: flex; flex-direction: inherit; align-items: center; gap: 4px; }
.q-dock-group:empty, .q-dock-group[hidden], main:not(.q-dock-floating) > .q-dock-grip,
main.q-dock-no-channels .q-dock-window > .q-dock-swatch,
main.q-dock-no-channels .q-dock-channels { display: none; }
.q-dock-windows { flex: 1 0 auto; }
${later} {
  padding-inline-start: 4px;
  border-inline-start: 1px solid ${border};
}
main.q-dock-side ${later} {
  padding: 4px 0 0;
  border: 0;
  border-top: 1px solid ${border};
}
.q-dock-grip {
  flex: none;
  align-self: stretch;
  width: 20px;
  padding: 0;
  border: 0;
  background: radial-gradient(currentColor 1px, transparent 1.5px) center / 6px 6px;
  color: ${tokenVar('color.textMuted')};
  cursor: grab;
  touch-action: none;
}
.q-dock-window { display: flex; flex-direction: inherit; align-items: center; gap: 2px; }
.q-dock-channels { gap: 2px; }
.q-dock-tile {
  display: grid;
  flex: none;
  place-items: center;
  width: var(--dock-tile);
  height: var(--dock-tile);
  padding: 0;
  font-weight: ${tokenVar('font.weight.strong')};
}
.q-dock-tile img { width: var(--dock-icon); height: var(--dock-icon); }
.q-dock-tile svg { width: calc(var(--dock-icon) - 4px); height: calc(var(--dock-icon) - 4px); }
/* The Sign out button opens on the dock's inner side, so the tile stays under the pointer. */
.q-dock-session { flex-direction: row-reverse; }
main.q-dock-side .q-dock-session { flex-direction: column-reverse; }
.q-dock-confirm {
  font-size: 10px;
  line-height: 1.1;
  border: 1px solid ${border};
}
/* Big enough to press. The ring in it has the channel's colour, and its number for those who
   cannot tell colours apart. */
.q-dock-swatch {
  display: grid;
  flex: none;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border-radius: 50%;
}
.q-dock-swatch::before {
  content: attr(data-glyph);
  box-sizing: border-box;
  width: 18px;
  height: 18px;
  border: 3px solid var(--dock-swatch, ${border});
  border-radius: 50%;
  font: ${tokenVar('font.weight.strong')} 10px/12px ${tokenVar('font.family.body')};
  text-align: center;
  forced-color-adjust: preserve-parent-color;
}
.q-dock-swatch[aria-pressed='true']:not(:focus-visible) {
  outline: 2px solid currentColor;
  outline-offset: -2px;
}
`;

/** What the dock does when the user presses a window's parts. */
export interface WindowActions {
  /** Brings the window to the front. */
  focus: (instanceId: string) => void;
  /**
   * Shows the user channels to put the window on, or hides them; `undefined` when the dock may
   * not put windows on channels.
   */
  toggle: ((instanceId: string) => void) | undefined;
  /** Puts the window on the user channel `channelId`, or on none. */
  join: (instanceId: string, channelId: string | null) => void;
}

/** A button of class `className`, named `label` for people and screen readers. */
function labelled(className: string, label: string, onClick: () => void): HTMLButtonElement {
  const made = button('', className, onClick);
  made.title = label;
  made.setAttribute('aria-label', label);
  return made;
}

/**
 * A square button named `title` that shows the first of `icons`, or the title's first letter
 * when there is none or it does not load.
 */
export function tile(
  title: string,
  icons: readonly Icon[] | undefined,
  onClick: () => void,
): HTMLButtonElement {
  const made = labelled('q-flat q-dock-tile', title, onClick);
  const letter = Array.from(title)[0]?.toUpperCase() ?? '';
  const src = icons?.[0]?.src;
  if (src === undefined) {
    made.textContent = letter;
  } else {
    const image = document.createElement('img');
    image.alt = '';
    image.addEventListener('error', () => {
      made.textContent = letter;
    });
    image.src = src;
    made.append(image);
  }
  return made;
}

/** A group of the dock's buttons, named `label` for screen readers. */
export function group(label: string, className = ''): HTMLElement {
  const made = document.createElement('div');
  made.className = `q-dock-group ${className}`.trim();
  made.setAttribute('role', 'group');
  made.setAttribute('aria-label', label);
  return made;
}

/**
 * An open app window, named `title`: a tile that brings it to the front, and a swatch of its
 * user channel, which shows the channels to put it on if the dock may.
 * When `expanded`, those follow, as swatches with `data-channel` set. Each button's `data-key`
 * finds it again after the dock redraws.
 */
export function windowEntry(
  strings: OwnStrings,
  window: WindowInfo,
  title: string,
  icons: readonly Icon[] | undefined,
  channels: readonly Channel[],
  expanded: boolean,
  actions: WindowActions,
): HTMLElement {
  const { instanceId } = window;
  const current = channels.find((channel) => channel.id === window.channel);
  const front = tile(title, icons, () => {
    actions.focus(instanceId);
  });
  front.dataset['key'] = `${instanceId} window`;
  const { toggle } = actions;
  let picker: HTMLElement;
  if (toggle === undefined) {
    picker = swatch(current, swatchName(strings, title, current, false));
  } else {
    picker = swatch(current, swatchName(strings, title, current, true), () => {
      toggle(instanceId);
    });
    picker.setAttribute('aria-expanded', String(expanded));
  }
  picker.dataset['key'] = `${instanceId} channel`;
  const entry = document.createElement('div');
  entry.className = 'q-dock-window';
  entry.dataset['app'] = window.appId;
  entry.append(front, picker);
  if (expanded) {
    entry.append(choices(strings, instanceId, channels, window.channel, actions));
  }
  return entry;
}

/**
 * The name of the swatch of the window named `title`, on `channel` or on none, which offers to
 * change it if it `changes`.
 */
function swatchName(
  strings: OwnStrings,
  title: string,
  channel: Channel | undefined,
  changes: boolean,
): string {
  if (channel === undefined) {
    return strings.text(changes ? 'changeNoChannel' : 'onNoChannel', { window: title });
  }
  const values = { window: title, channel: nameOf(channel) };
  return strings.text(changes ? 'changeChannel' : 'onChannel', values);
}

/** The swatches of no channel and of each of `channels`, `current` pressed. */
function choices(
  strings: OwnStrings,
  instanceId: string,
  channels: readonly Channel[],
  current: string | null,
  { join }: WindowActions,
): HTMLElement {
  const row = group(strings.text('userChannels'), 'q-dock-channels');
  for (const channel of [undefined, ...channels]) {
    const id = channel?.id ?? null;
    const name = channel ? nameOf(channel) : strings.text('noChannel');
    const made = swatch(channel, name, () => {
      join(instanceId, id);
    });
    made.dataset['key'] = `${instanceId} ${String(id)}`;
    made.dataset['channel'] = id ?? '';
    made.setAttribute('aria-pressed', String(id === current));
    row.append(made);
  }
  return row;
}

/**
 * A round button named `label`, with the colour and the glyph of `channel`, or neither for none, or
 * without `onClick` a round picture.
 */
function swatch(channel: Channel | undefined, label: string, onClick?: () => void): HTMLElement {
  const made =
    onClick === undefined ? picture(label) : labelled('q-flat q-dock-swatch', label, onClick);
  const { color, glyph = '' } = channel?.displayMetadata ?? {};
  if (color !== undefined) {
    made.style.setProperty('--dock-swatch', color);
  }
  made.dataset['glyph'] = glyph;
  return made;
}

/** A picture of class `q-dock-swatch`, named `label` for people and screen readers. */
function picture(label: string): HTMLElement {
  const made = document.createElement('span');
  made.className = 'q-dock-swatch';
  made.title = label;
  made.setAttribute('role', 'img');
  made.setAttribute('aria-label', label);
  return made;
}

/** The channel's name for people. */
function nameOf(channel: Channel): string {
  return channel.displayMetadata?.name ?? channel.id;
}

/**
 * A tile that offers to sign the user out: it shows a Sign out button, which calls `signOut`.
 * Pressing the tile again, Escape, a press or the keyboard going elsewhere in the dock, or going
 * to another window hides the button. It leaves the keyboard on the tile, so a held key that
 * shows the button does not press it.
 */
export function signOutTile(strings: OwnStrings, signOut: () => void): HTMLElement {
  const part = group(strings.text('session'), 'q-dock-session');
  const confirm = button(strings.text('signOut'), 'q-flat q-dock-tile q-dock-confirm', signOut);
  const expand = (expanded: boolean): void => {
    if (expanded) {
      part.append(confirm);
    } else {
      confirm.remove();
    }
    offer.setAttribute('aria-expanded', String(expanded));
  };
  // By what happens elsewhere, not by focus leaving the tile: WebKit does not focus a pressed
  // button, so the button would go before the press reached it.
  const elsewhere = (event: Event): void => {
    if (confirm.isConnected && !(event.target instanceof Node && part.contains(event.target))) {
      expand(false);
    }
  };
  const offer = labelled('q-flat q-dock-tile', strings.text('signOutOffer'), () => {
    expand(!confirm.isConnected);
  });
  offer.append(powerIcon());
  offer.setAttribute('aria-expanded', 'false');
  part.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && confirm.isConnected) {
      expand(false);
      offer.focus();
    }
  });
  document.addEventListener('pointerdown', elsewhere);
  document.addEventListener('focusin', elsewhere);
  window.addEventListener('blur', elsewhere);
  part.append(offer);
  return part;
}

/** How far one press of an arrow key moves a floating dock, in logical pixels. */
const STEP = 16;
/** The edge each arrow key moves a floating dock towards. */
const ARROWS: Partial<Record<string, Edge>> = {
  ArrowLeft: 'left',
  ArrowRight: 'right',
  ArrowUp: 'top',
  ArrowDown: 'bottom',
};

/**
 * The grip a floating dock is moved by: dragging it with the main button, or pressing an arrow
 * key, asks `moveTo` to put the dock, which is at `at`, somewhere else. The arrows go the way
 * they point on the screen, whichever way the page's text runs.
 */
export function grip(
  strings: OwnStrings,
  at: () => Position | undefined,
  moveTo: (to: Position) => void,
): HTMLButtonElement {
  const made = labelled('q-dock-grip', strings.text('moveDock'), () => undefined);
  let drag: { pointer: Position; dock: Position } | undefined;
  made.addEventListener('pointerdown', (event) => {
    const dock = at();
    if (event.button === 0 && dock !== undefined) {
      drag = { pointer: { x: event.screenX, y: event.screenY }, dock };
      made.setPointerCapture(event.pointerId);
    }
  });
  made.addEventListener('pointermove', (event) => {
    if (drag !== undefined) {
      const { pointer, dock } = drag;
      moveTo({ x: dock.x + event.screenX - pointer.x, y: dock.y + event.screenY - pointer.y });
    }
  });
  const drop = (): void => {
    drag = undefined;
  };
  made.addEventListener('pointerup', drop);
  made.addEventListener('pointercancel', drop);
  made.addEventListener('keydown', (event) => {
    const edge = ARROWS[event.key];
    const dock = at();
    if (edge !== undefined && dock !== undefined) {
      event.preventDefault();
      const [dx, dy] = AWAY[edge];
      moveTo({ x: dock.x + dx * STEP, y: dock.y + dy * STEP });
    }
  });
  return made;
}

/** A power symbol in the text's colour. */
function powerIcon(): SVGSVGElement {
  const SVG = 'http://www.w3.org/2000/svg';
  const icon = document.createElementNS(SVG, 'svg');
  const look = {
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': '2',
    'stroke-linecap': 'round',
    'aria-hidden': 'true',
  };
  for (const [name, value] of Object.entries(look)) {
    icon.setAttribute(name, value);
  }
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', 'M12 3v9M6.3 6.3a8 8 0 1 0 11.4 0');
  icon.append(path);
  return icon;
}
