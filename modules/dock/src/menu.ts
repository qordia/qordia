import type { DeskApp } from '@qordia/module';
import { moveByKeys, tokenVar } from '@qordia/ui-kit';

import { PIN, type ShownApp, mark } from './entry';
import { dismisses, face, group, labelled, named, picture, px, relabel, strokes } from './parts';
import { type Desk, unsorted } from './shown';
import type { OwnStrings } from './strings';
import { APART, COLUMN, GAP, PADDING } from './unfold';

const border = tokenVar('color.border');

export const MENU_CSS = `
body {
  /* What the page has over the window's size at its end, as it is in whole logical pixels. */
  --dock-past: max(0px, calc(100vw - var(--dock-wide, 100vw)));
  --dock-under: max(0px, calc(100vh - var(--dock-high, 100vh)));
  /* Where the menu starts, from the bar's edge of the window. */
  --dock-beyond: var(--dock-thick);
}
.q-dock-menu {
  position: fixed;
  inset: 0 var(--dock-past) var(--dock-under) 0;
  box-sizing: border-box;
  overflow: hidden auto;
  border: 0 solid ${border};
  scrollbar-width: thin;
}
/* Until the window makes room for it, so that it neither covers the bar nor takes a press meant for it. */
body:not([data-menu]) > .q-dock-menu { opacity: 0; pointer-events: none; }
/* The menu fills the window but for the bar, which stays where it is as the window grows. */
[data-menu='below'] > .q-dock-menu { top: var(--dock-beyond); border-top-width: 1px; }
[data-menu='above'] > .q-dock-menu {
  bottom: calc(var(--dock-beyond) + var(--dock-under));
  border-bottom-width: 1px;
}
[data-menu='right'] > .q-dock-menu { left: var(--dock-beyond); border-left-width: 1px; }
[data-menu='left'] > .q-dock-menu {
  right: calc(var(--dock-beyond) + var(--dock-past));
  border-right-width: 1px;
}
[data-menu='above'] > main { top: auto; bottom: var(--dock-under); }
[data-menu='left'] > main { left: auto; right: var(--dock-past); }
[data-ends] > main { left: auto; right: calc(var(--dock-past) + var(--dock-spare)); }
/* A panel of its own, with a line all around it that takes no room from its columns. */
[data-apart] { --dock-beyond: calc(var(--dock-thick) + ${px(APART)}); }
[data-apart] > .q-dock-menu { outline: 1px solid ${border}; outline-offset: -1px; }
[data-menu][data-apart] > .q-dock-menu { border-width: 0; }
.q-dock-sections {
  box-sizing: border-box;
  padding: 0 ${px(PADDING.right)} 10px ${px(PADDING.left)};
  columns: ${px(COLUMN)};
  column-gap: ${px(GAP)};
}
.q-dock-section { padding-top: 8px; break-inside: avoid; }
.q-dock-section h2 {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  padding: 2px 8px;
  color: ${tokenVar('color.textMuted')};
  font-size: ${tokenVar('font.size.sm')};
  font-weight: ${tokenVar('font.weight.strong')};
}
.q-dock-section h2 img { width: 16px; height: 16px; }
.q-dock-item { display: flex; }
.q-dock-item > button { min-height: 36px; padding: 4px 8px; }
.q-dock-open {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 8px;
  min-width: 0;
  text-align: start;
}
.q-dock-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.q-dock-face { position: relative; display: grid; flex: none; place-items: center; width: 24px; height: 28px;
  font-weight: ${tokenVar('font.weight.strong')}; }
.q-dock-face img { width: 24px; height: 24px; }
.q-dock-pin { flex: none; opacity: 0; }
.q-dock-pin svg { display: block; width: 16px; height: 16px; }
.q-dock-pin[data-pinned] { color: ${tokenVar('color.accent')}; }
.q-dock-pin[data-pinned] svg { fill: currentColor; }
.q-dock-item:hover > .q-dock-pin, .q-dock-pin:focus-visible, .q-dock-pin[data-pinned] { opacity: 1; }
@media (hover: none) { .q-dock-pin { opacity: 1; } }
`;

/** The four squares of the All apps button. */
const SQUARES = 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z';
/** How many lines of apps and headings make another column of a menu, up to `COLUMNS`. */
const LINES = 10;
const COLUMNS = 3;

/** The apps of a category, under its name. */
interface Section {
  title: string;
  icon?: string | undefined;
  apps: DeskApp[];
}

/** The apps by category, both in the desk's order, and last, under `other`, those with none. */
function sectionsOf(desk: Desk, other: string): Section[] {
  const sections: Section[] = desk.categories.map(({ title, icon, apps }) => ({
    title,
    icon,
    apps: desk.apps.filter(({ appId }) => apps.includes(appId)),
  }));
  const rest = unsorted(desk);
  if (sections.length > 0 && rest.length > 0) {
    sections.push({ title: other, apps: rest });
  }
  return sections;
}

/** What the user does with the menu. */
interface MenuActs {
  /** Opens the menu, or closes it. */
  turn: (open: boolean) => void;
  /** Does what the app's button in the bar does. */
  press: (appId: string) => void;
  /** Pins the app, or takes its pin out. */
  pin: (appId: string, pinned: boolean) => void;
}

/** The menu of the desk's apps. */
export interface Menu {
  /** The group of the button that opens it. */
  opener: HTMLElement;
  /** The menu itself, which goes beside the dock's bar. It hears `toggle` as it opens or closes. */
  panel: HTMLElement;
  /** How high it is at `width` with all its apps in sight, while it is open. */
  heightAt: (width: number) => number;
  /** How many columns of apps it is best shown in, where there is room. */
  columns: number;
  /** Opens it, where the dock offers it, and gives the keyboard to its first app. */
  enter: () => void;
  /** Has the dock offer the menu, or not, and show it if `open`, with each app as `shown` has it. */
  show: (offered: boolean, open: boolean, shown: (app: DeskApp) => ShownApp) => void;
}

/** An app in the menu: a button that opens it, and one that pins it. */
function item(strings: OwnStrings, app: DeskApp, { press, pin }: MenuActs) {
  const { appId, title = appId, icons } = app;
  let pinned = false;
  const name = document.createElement('span');
  name.className = 'q-dock-name';
  name.textContent = title;
  const icon = document.createElement('span');
  icon.className = 'q-dock-face';
  face(icon, title, icons, 'lazy');
  const button = labelled('q-flat q-dock-open', title, () => {
    press(appId);
  });
  button.append(icon, name);
  const pins = labelled('q-flat q-dock-pin', title, () => {
    pin(appId, !pinned);
  });
  pins.append(strokes(PIN));
  const element = document.createElement('div');
  element.className = 'q-dock-item';
  element.append(button, pins);
  const show = (shown: ShownApp): void => {
    pinned = shown.pinned === true;
    mark(strings, button, shown);
    pins.hidden = shown.pinned === undefined;
    pins.toggleAttribute('data-pinned', pinned);
    relabel(pins, strings.text(pinned ? 'unpin' : 'pin', { app: title }));
  };
  return { app, element, button, show };
}

/** `items`, under the heading `title`, after its `icon` if it has one. */
function sectionOf({ title, icon }: Section, items: readonly HTMLElement[]): HTMLElement {
  const heading = document.createElement('h2');
  heading.append(...(icon === undefined ? [] : [picture(icon, '', 'lazy')]), title);
  const section = named(title, 'q-dock-section');
  section.append(heading, ...items);
  return section;
}

/**
 * The button, named `label`, that has `turn` open or close `panel`. Escape, pressed on it or in `panel`,
 * closes that, as going elsewhere does. Opened with a key, `panel` takes the keyboard by `enter`, and
 * a held Enter does not press what has it then too.
 */
function opens(
  label: string,
  icon: string | undefined,
  panel: HTMLElement,
  { turn, enter }: Pick<MenuActs, 'turn'> & Pick<Menu, 'enter'>,
): HTMLButtonElement {
  const button = labelled('q-flat q-dock-tile', label, () => undefined);
  const squares = strokes(SQUARES);
  button.append(icon === undefined ? squares : picture(icon, squares));
  button.setAttribute('aria-controls', panel.id);
  button.addEventListener('click', ({ detail }) => {
    if (panel.hidden && detail === 0) {
      enter();
    } else {
      turn(panel.hidden);
    }
  });
  panel.addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && event.repeat) {
      event.preventDefault();
    }
  });
  dismisses([button, panel], button, () => {
    if (panel.hidden) {
      return false;
    }
    turn(false);
    return true;
  });
  return button;
}

/**
 * The menu of the apps of `desk`, by category, and the button that opens it. Escape, a press or the
 * keyboard going elsewhere in the dock, or going to another window closes it. Opened with a key, it
 * takes the keyboard, and moves it by the arrow keys.
 */
export function appsMenu(strings: OwnStrings, desk: Desk, acts: MenuActs): Menu {
  const label = strings.text('allApps');
  const panel = named(label, 'q-dock-menu');
  panel.id = 'q-dock-menu';
  panel.hidden = true;
  const list = document.createElement('div');
  list.className = 'q-dock-sections';
  panel.append(list);
  const sections = sectionsOf(desk, strings.text('otherApps'));
  const items = sections.flatMap((section) => {
    const made = section.apps.map((app) => item(strings, app, acts));
    list.append(
      sectionOf(
        section,
        made.map(({ element }) => element),
      ),
    );
    return made;
  });
  const enter = (): void => {
    acts.turn(true);
    if (!panel.hidden) {
      // The window has yet to grow, so there is nowhere to scroll to.
      items[0]?.button.focus({ preventScroll: true });
    }
  };
  const button = opens(label, desk.menuIcon, panel, { turn: acts.turn, enter });
  const opener = group(label);
  opener.append(button);
  moveByKeys(
    panel,
    items.map(({ button: its }) => its),
  );
  return {
    opener,
    panel,
    heightAt(width) {
      // As wide as the menu will be, whatever the window is now.
      list.style.width = px(width);
      // And its border.
      return Math.ceil(list.getBoundingClientRect().height) + 1;
    },
    enter,
    columns: Math.min(COLUMNS, Math.ceil((items.length + sections.length) / LINES)),
    show(offered, open, shown) {
      const turned = panel.hidden === open;
      opener.hidden = !offered;
      panel.hidden = !open;
      button.setAttribute('aria-expanded', String(open));
      if (open) {
        for (const { app, show } of items) {
          show(shown(app));
        }
      }
      if (turned) {
        panel.dispatchEvent(new Event('toggle'));
      }
    },
  };
}
