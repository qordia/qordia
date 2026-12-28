import type { Monitor, Placement, ThisWindow } from '@qordia/module';

import type { Menu } from './menu';
import { px } from './parts';
import type { Where } from './place';
import { APART, menuWidth, unfolded } from './unfold';

/** Where the dock's bar goes: `placed` on `monitor`. */
interface Found {
  readonly monitor: Monitor;
  readonly placed: Required<Placement>;
}

type Find = (monitors: Monitor[]) => Found | undefined;

/** Has the dock's window make room for its menu. */
export interface Folder {
  /** Whether the menu is open. */
  readonly opens: boolean;
  /** Whether the menu has closed, and the window still has the room it took. */
  readonly closes: boolean;
  /** Makes room for the menu of a bar `where` it is, as `find` says. */
  unfold(where: Where, find: Find): Promise<void>;
  /** Takes the room back, so that the window is the bar's, as `find` says. */
  fold(find: Find): Promise<void>;
  /** Notes that the window is the bar's again. */
  folded(): void;
}

/**
 * Makes room in the dock's `window` for its `menu`. The window stays on its monitor, so unlike
 * `window.place` this asks for the monitors once: its bar is not where it belongs until the window has
 * both moved and changed size.
 */
export function folder(window: ThisWindow, { panel, columns, heightAt }: Menu): Folder {
  const { dataset, style } = document.body;
  /** Whether the window has room for the menu, from before it grows until it has shrunk. */
  let roomy = false;
  /** How far a floating bar is from its menu: not at all once a desk showed what is between them. */
  let apart = APART;
  /** Opens the menu of a bar `placed` `where` it is on `monitor`. Answers whether it is apart from the bar. */
  const opened = ({ monitor, placed }: Found, where: Where): Promise<boolean> => {
    const bar = { ...placed.position, ...placed.size };
    const width = menuWidth(monitor, bar, where, columns);
    const open = unfolded(monitor, bar, where, { width, height: heightAt(width) }, apart);
    const { size, parts } = open.placed;
    // Before the window grows, so that the bar is at the end of it where it stays.
    dataset['menu'] = open.side;
    document.body.toggleAttribute('data-ends', open.ends);
    document.body.toggleAttribute('data-apart', parts.length > 0);
    style.setProperty('--dock-wide', px(size.width));
    style.setProperty('--dock-high', px(size.height));
    return window.setBounds(open.placed);
  };
  return {
    get opens() {
      return !panel.hidden;
    },
    get closes() {
      return panel.hidden && roomy;
    },
    async unfold(where, find) {
      const found = find(await window.monitors());
      if (found === undefined || panel.hidden) {
        return;
      }
      roomy = true;
      if (!(await opened(found, where)) && where === 'floating' && apart > 0) {
        apart = 0;
        await opened(found, where);
      }
    },
    async fold(find) {
      const found = find(await window.monitors());
      if (found !== undefined) {
        await window.setBounds({ ...found.placed, parts: [] });
      }
    },
    folded() {
      roomy = false;
      delete dataset['menu'];
      delete dataset['ends'];
      delete dataset['apart'];
    },
  };
}
