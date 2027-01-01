import type { Icon } from '@finos/fdc3-standard';
import { button, tokenVar } from '@qordia/ui-kit';

import type { OwnStrings } from './strings';

/** `length` pixels, as CSS has them. */
export const px = (length: number): string => `${String(length)}px`;

const border = tokenVar('color.border');
/** A group of the dock that shows, after another that does. */
const later = '.q-dock-group:not([hidden], :empty) ~ .q-dock-group';

export const CSS = `
/* On the body, as its menu goes beside the bar. */
body { --dock-thick: 52px; }
main {
  /* The tiles fill the dock's thickness but for its padding and a little room. */
  --dock-tile: calc(var(--dock-thick) - 16px);
  --dock-icon: calc(var(--dock-tile) * 2 / 3);
  position: fixed;
  top: 0;
  left: 0;
  display: flex;
  align-items: center;
  gap: 4px;
  box-sizing: border-box;
  width: 100vw;
  height: var(--dock-thick);
  padding: 6px;
  overflow: auto;
  scrollbar-width: thin;
}
/* The bar scrolls, not the page, which is for a moment smaller than a bar that grows. */
:root { overflow: hidden; }
main.q-dock-side { flex-direction: column; width: var(--dock-thick); height: 100vh; }
/* As long as its buttons need, which its window then is too. */
main.q-dock-floating { width: max-content; max-width: var(--dock-room); }
/* Letting go now takes the dock elsewhere than where it is. */
main.q-dock-lands { outline: 2px solid ${tokenVar('color.accent')}; outline-offset: -2px; }
.q-dock-group { display: flex; flex-direction: inherit; align-items: center; gap: 4px; }
.q-dock-group:empty, .q-dock-group[hidden], main.q-dock-fixed > .q-dock-grip { display: none; }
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
main.q-dock-side > .q-dock-grip { width: auto; height: 20px; }
.q-dock-app { display: flex; flex-direction: inherit; align-items: center; gap: 2px; }
.q-dock-channels, .q-dock-windows { gap: 2px; }
/* The windows of an app belong to the button before them. */
.q-dock-windows { border-radius: ${tokenVar('radius.md')};
  background: color-mix(in srgb, currentColor 10%, transparent); }
.q-dock-tile {
  position: relative;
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
/* The line under an app that is open, longer if it has several windows or programs. */
.q-dock-tile[data-open='one']::after, .q-dock-tile[data-open='several']::after,
[data-open='one'] > .q-dock-face::after, [data-open='several'] > .q-dock-face::after {
  content: '';
  position: absolute;
  inset-block-end: 0;
  width: 8px;
  border-block-end: 3px solid ${tokenVar('color.accent')};
  border-radius: 2px;
}
.q-dock-tile[data-open='several']::after, [data-open='several'] > .q-dock-face::after { width: 20px; }
/* An app that cannot start here, which the user may still try. */
.q-dock-tile[data-unavailable], .q-dock-open[data-unavailable] { color: ${tokenVar('color.textMuted')}; }
[data-unavailable] img { opacity: 0.4; filter: grayscale(1); }
/* The Sign out button covers the tile before its own, so none moves from under the pointer. */
.q-dock-session { position: relative; }
.q-dock-confirm {
  position: absolute;
  inset-inline-end: calc(100% + 4px);
  background: ${tokenVar('color.surface')};
  font-size: 10px;
  line-height: 1.1;
  border: 1px solid ${border};
}
main.q-dock-side .q-dock-confirm { inset-block-end: calc(100% + 4px); inset-inline-end: auto; }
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
.q-dock-swatch::before, .q-dock-badge::before {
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
/* The channel of a window or program, on the corner of its button or number. */
.q-dock-badge { position: absolute; inset-block-start: -2px; inset-inline-end: -2px; }
.q-dock-badge::before {
  display: block;
  width: 16px;
  height: 16px;
  border-width: 2px;
  background: ${tokenVar('color.surface')};
  color: ${tokenVar('color.text')};
}
.q-dock-swatch[aria-pressed='true']:not(:focus-visible) {
  outline: 2px solid currentColor;
  outline-offset: -2px;
}
`;

/** A button of class `className`, named `label` for people and screen readers. */
export function labelled(className: string, label: string, onClick: () => void): HTMLButtonElement {
  const made = button('', className, onClick);
  relabel(made, label);
  return made;
}

/** What only shows something, of class `className`, named `label` for people and screen readers. */
export function sign(className: string, label: string): HTMLElement {
  const made = document.createElement('span');
  made.className = className;
  made.setAttribute('role', 'img');
  relabel(made, label);
  return made;
}

/** Names `button` `label` for people and screen readers. */
export function relabel(button: HTMLElement, label: string): void {
  button.title = label;
  button.setAttribute('aria-label', label);
}

/** The image at `src`, or `instead` of one that does not load. A `lazy` one loads once it shows. */
export function picture(
  src: string,
  instead: Node | string,
  loading: 'eager' | 'lazy' = 'eager',
): HTMLImageElement {
  const image = document.createElement('img');
  image.alt = '';
  image.addEventListener('error', () => {
    image.replaceWith(instead);
  });
  image.loading = loading;
  image.src = src;
  return image;
}

/**
 * Has `on` show the first of `icons`, or the first letter of `title` when there is none or it does not
 * load. A `lazy` one loads once it shows.
 */
export function face(
  on: HTMLElement,
  title: string,
  icons: readonly Icon[] | undefined,
  loading?: 'eager' | 'lazy',
): void {
  const letter = Array.from(title)[0]?.toUpperCase() ?? '';
  const src = icons?.[0]?.src;
  on.append(src === undefined ? letter : picture(src, letter, loading));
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
  face(made, title, icons);
  return made;
}

/**
 * Has `close` close what `button` shows, and answer whether it was open: at Escape in one of `parts`,
 * which gives `button` the keyboard back, at a press or the keyboard going elsewhere in the dock, and as
 * the user goes to another window. By what happens elsewhere, not by focus leaving a button: WebKit does
 * not focus a pressed button, so what it shows would go before the press reached it.
 */
export function dismisses(
  parts: readonly HTMLElement[],
  button: HTMLElement,
  close: () => boolean,
): void {
  for (const part of parts) {
    part.addEventListener('keydown', ({ key }) => {
      if (key === 'Escape' && close()) {
        button.focus();
      }
    });
  }
  const heard = ({ target }: Event): void => {
    if (!parts.some((part) => target instanceof Node && part.contains(target))) {
      close();
    }
  };
  document.addEventListener('pointerdown', heard);
  document.addEventListener('focusin', heard);
  window.addEventListener('blur', close);
}

/** A group of the bar's buttons, named `label` for screen readers. */
export function group(label: string, className = ''): HTMLElement {
  return named(label, `q-dock-group ${className}`.trim());
}

/** What belongs together, of class `className`, named `label` for screen readers. */
export function named(label: string, className: string): HTMLElement {
  const made = document.createElement('div');
  made.className = className;
  made.setAttribute('role', 'group');
  made.setAttribute('aria-label', label);
  return made;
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
  const offer = labelled('q-flat q-dock-tile', strings.text('signOutOffer'), () => {
    expand(!confirm.isConnected);
  });
  offer.append(strokes('M12 3v9M6.3 6.3a8 8 0 1 0 11.4 0'));
  offer.setAttribute('aria-expanded', 'false');
  dismisses([part], offer, () => {
    const open = confirm.isConnected;
    expand(false);
    return open;
  });
  part.append(offer);
  return part;
}

/** An icon that draws `path`, in a square of 24, in the text's colour. */
export function strokes(path: string): SVGSVGElement {
  const SVG = 'http://www.w3.org/2000/svg';
  const icon = document.createElementNS(SVG, 'svg');
  const look = {
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': '2',
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
    'aria-hidden': 'true',
  };
  for (const [name, value] of Object.entries(look)) {
    icon.setAttribute(name, value);
  }
  const drawn = document.createElementNS(SVG, 'path');
  drawn.setAttribute('d', path);
  icon.append(drawn);
  return icon;
}
