import type { Monitor, PartedPlacement, Rect, Size } from '@qordia/module';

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
/** How far from a floating bar its menu is, which is a panel of its own as the bar keeps its size. */
export const APART = 8;
/**
 * A floating bar is a multiple of this many logical pixels long, and its window grows by one: whole pixels
 * of the screen at 125, 150 and 175 % too, so the bar stays on the very pixels it was on.
 */
export const STEP = 4;

/** The dock's window with its menu open. */
interface Unfolded {
  placed: PartedPlacement;
  /** Where the menu lies in it. */
  side: Side;
  /** Whether the bar is at the right end of it, as the window reaches further left than the bar. */
  ends: boolean;
}

/** How much the window grows for something that needs `needed`, where there is `room`. */
function growth(needed: number, room: number): number {
  return STEP * Math.max(0, Math.min(Math.ceil(needed / STEP), Math.floor(room / STEP)));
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
  return bar.width + growth(best - bar.width, room - bar.width);
}

/**
 * The window of a dock whose `bar` is `where` on `monitor`, with its menu open, whose apps need the size
 * `menu`: the bar where it was, and the menu away from its edge, or under a floating bar, or over it
 * where there is more room. The menu is only as high as the room there, and scrolls. A floating bar is
 * `apart` from its menu.
 */
export function unfolded(
  monitor: Monitor,
  bar: Rect,
  where: Where,
  menu: Size,
  apart = APART,
): Unfolded {
  if (isSide(where)) {
    return beside(bar, menu.width, where === 'left' ? 'right' : 'left');
  }
  const { work } = monitor;
  const over = bar.y - work.y;
  const under = work.y + work.height - (bar.y + bar.height);
  if (where !== 'floating') {
    const room = Math.min(where === 'top' ? under : over, work.height * SHARE);
    return stacked(bar, menu, { up: where === 'bottom', ends: false, room, apart: 0 });
  }
  const up = menu.height + apart > under && over > under;
  const ends = bar.x + menu.width > work.x + work.width;
  return stacked(bar, menu, { up, ends, room: up ? over : under, apart });
}

/** The window with a menu `wide` along the whole of `bar`, on its `side`. */
function beside(bar: Rect, wide: number, side: 'left' | 'right'): Unfolded {
  const left = side === 'left';
  const placed = {
    position: { x: left ? bar.x - wide : bar.x, y: bar.y },
    size: { width: bar.width + wide, height: bar.height },
    parts: [],
  };
  return { placed, side, ends: false };
}

/** Where the menu over or under a bar goes. */
interface Stack {
  /** Whether it is over the bar. */
  up: boolean;
  /** Whether it ends with the bar, rather than start with it. */
  ends: boolean;
  /** How far from the bar it can reach. */
  room: number;
  /** How far from the bar it starts. */
  apart: number;
}

/** The window with `menu` over or under `bar`. */
function stacked(bar: Rect, menu: Size, { up, ends, room, apart }: Stack): Unfolded {
  const reach = growth(menu.height + apart, room);
  const { width } = menu;
  const before = ends ? width - bar.width : 0;
  const parts = [
    { ...bar, x: before, y: up ? reach : 0 },
    { x: 0, y: up ? 0 : bar.height + apart, width, height: reach - apart },
  ];
  const placed = {
    position: { x: bar.x - before, y: up ? bar.y - reach : bar.y },
    size: { width, height: bar.height + reach },
    parts: apart > 0 ? parts : [],
  };
  return { placed, side: up ? 'above' : 'below', ends };
}
