import type { Monitor, Placement, ThisWindow } from '@qordia/module';

import type { Menu } from './menu';
import type { Where } from './place';
import { menuWidth, unfolded } from './unfold';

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
  const { dataset } = document.body;
  /** Whether the window has room for the menu, from before it grows until it has shrunk. */
  let roomy = false;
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
      const { monitor, placed } = found;
      const bar = { ...placed.position, ...placed.size };
      const width = menuWidth(monitor, bar, where, columns);
      const open = unfolded(monitor, bar, where, { width, height: heightAt(width) });
      roomy = true;
      // Before the window grows, so that the bar is at the end of it where it stays.
      dataset['menu'] = open.side;
      document.body.toggleAttribute('data-ends', open.ends);
      await window.setBounds(open.placed);
    },
    async fold(find) {
      const found = find(await window.monitors());
      if (found !== undefined) {
        await window.setBounds(found.placed);
      }
    },
    folded() {
      roomy = false;
      delete dataset['menu'];
      delete dataset['ends'];
    },
  };
}
