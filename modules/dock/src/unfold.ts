import type { Monitor, Placement, Rect, Size } from '@qordia/module';

import { type Where, isSide } from './place';

/** Which side of the dock's bar its menu opens on. */
type Side = 'above' | 'below' | 'left' | 'right';

/** How wide a column of apps in the menu is, the gap between two, and what is beside them all, in logical pixels. */
export const COLUMN = 188;
export const GAP = 8;
export const PADDING = { left: 8, right: 12 };
/** How wide the menu of a dock along a side is. */
const BESIDE = 240;
/** How much of the work area a menu along the top or bottom covers at most. */
const SHARE = 0.6;

/** The dock's window with its menu open. */
interface Unfolded {
  placed: Required<Placement>;
  /** Where the menu lies in it. */
  side: Side;
  /** Whether the bar is at the right end of it, as the window reaches further left than the bar. */
  ends: boolean;
}

/**
 * How wide the menu opens from the dock's `bar`, which is `where` on `monitor`: as wide as a bar along
 * the top or bottom, and from a floating one, with `columns` of apps if there is room.
 */
export function menuWidth({ work }: Monitor, bar: Rect, where: Where, columns: number): number {
  if (isSide(where)) {
    return BESIDE;
  }
  if (where !== 'floating') {
    return bar.width;
  }
  const room = Math.max(work.x + work.width - bar.x, bar.x + bar.width - work.x);
  const best = columns * (COLUMN + GAP) - GAP + PADDING.left + PADDING.right;
  return Math.max(bar.width, Math.min(best, Math.floor(room)));
}

/**
 * The window of a dock whose `bar` is `where` on `monitor`, with its menu open, whose apps need the size
 * `menu`: the bar where it was, and the menu away from its edge, or under a floating bar, or over it
 * where there is more room. The menu is only as high as the room there, and scrolls.
 */
export function unfolded(monitor: Monitor, bar: Rect, where: Where, menu: Size): Unfolded {
  if (isSide(where)) {
    const side = where === 'left' ? 'right' : 'left';
    const position = { x: side === 'left' ? bar.x - menu.width : bar.x, y: bar.y };
    const size = { width: bar.width + menu.width, height: bar.height };
    return { placed: { position, size }, side, ends: false };
  }
  const { work } = monitor;
  const over = bar.y - work.y;
  const under = work.y + work.height - (bar.y + bar.height);
  if (where !== 'floating') {
    const room = Math.min(where === 'top' ? under : over, work.height * SHARE);
    return stacked(bar, menu, { up: where === 'bottom', ends: false, room });
  }
  const up = menu.height > under && over > under;
  const ends = bar.x + menu.width > work.x + work.width;
  return stacked(bar, menu, { up, ends, room: up ? over : under });
}

/** The window with `menu`, in at most `room`, over `bar` if `up`, or under it, ending with it if it `ends`. */
function stacked(
  bar: Rect,
  menu: Size,
  { up, ends, room }: { up: boolean; ends: boolean; room: number },
): Unfolded {
  const high = Math.floor(Math.min(menu.height, room));
  const position = {
    x: ends ? bar.x + bar.width - menu.width : bar.x,
    y: up ? bar.y - high : bar.y,
  };
  const size = { width: menu.width, height: bar.height + high };
  return { placed: { position, size }, side: up ? 'above' : 'below', ends };
}
