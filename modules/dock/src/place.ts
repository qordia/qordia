import type { Monitor, Placement, Position, Rect, ReservedEdge, Size } from '@qordia/module';

/** An edge of the primary monitor the dock may lie along. */
export type Edge = ReservedEdge['edge'];
/** Where the dock is: along an edge, or `floating`, where the user moves it. */
export type Where = Edge | 'floating';
/** How big the dock's buttons are. */
export type DockSize = 'small' | 'medium' | 'large';

/** How thick the dock is in logical pixels, for each size. */
export const THICKNESS: Record<DockSize, number> = { small: 44, medium: 52, large: 60 };
/** Which way a dock along each edge goes to hide. */
export const AWAY: Record<Edge, readonly [number, number]> = {
  left: [-1, 0],
  right: [1, 0],
  top: [0, -1],
  bottom: [0, 1],
};
/** How far a floating dock starts from the top of the work area. */
const FLOATING_GAP = 12;
/** How near the pointer comes to an edge for the dock to go along it, in logical pixels. */
const NEAR = 12;
/** How much of a hidden dock stays on the monitor, for the pointer to find. */
const PEEK = 4;

/** Whether the dock lies along a side, so its buttons run down. */
export function isSide(where: Where): boolean {
  return where === 'left' || where === 'right';
}

/** Where a dock `thick` pixels deep lies all along `edge` of the work area of `primary`. */
export function along({ work }: Monitor, edge: Edge, thick: number): Required<Placement> {
  const { x, y, width, height } = work;
  if (isSide(edge)) {
    return {
      position: { x: edge === 'left' ? x : x + width - thick, y },
      size: { width: thick, height },
    };
  }
  return {
    position: { x, y: edge === 'top' ? y : y + height - thick },
    size: { width, height: thick },
  };
}

/** Where the desk keeps a dock `thick` pixels deep along `edge` of `primary`, outside the work area it leaves. */
export function keptAlong(primary: Monitor, edge: Edge, thick: number): Required<Placement> {
  return beyond(along(primary, edge, thick), edge, thick);
}

/** `placed`, `by` pixels further out over `edge`. */
function beyond({ position, size }: Required<Placement>, edge: Edge, by: number) {
  const [dx, dy] = AWAY[edge];
  return { position: { x: position.x + dx * by, y: position.y + dy * by }, size };
}

/**
 * The place of a floating dock: its monitor's name, and how far along that monitor its corner is, from
 * 0 to 1. So it holds as the scale or the resolution changes, and as the dock gives back the strip it
 * kept, which is part of the monitor and not of the work area. A dock that gets longer grows at its
 * end while there is room, so its buttons stay under the pointer.
 */
export interface Spot {
  readonly monitor: string | null;
  readonly x: number;
  readonly y: number;
}

/** The spot that `kept`, which the desk kept for the dock, is, if it is one. */
export function spotOf(kept: unknown): Spot | undefined {
  const { monitor, x, y } = (kept ?? {}) as Partial<Record<keyof Spot, unknown>>;
  const share = (at: unknown): at is number => typeof at === 'number' && at >= 0 && at <= 1;
  const names = monitor === null || typeof monitor === 'string';
  return names && share(x) && share(y) ? { monitor, x, y } : undefined;
}

/** The spot of a dock of `size` with its corner at `corner` on `monitor`, or as near as fits there. */
export function spotAt({ name, area }: Monitor, corner: Position, size: Size): Spot {
  const share = (from: number, long: number, whole: number) =>
    Math.max(0, Math.min(from, whole - long)) / whole;
  return {
    monitor: name,
    x: share(corner.x - area.x, size.width, area.width),
    y: share(corner.y - area.y, size.height, area.height),
  };
}

/** The monitor of `spot`, or the primary one if there is no spot yet or its monitor went away. */
export function monitorOf(
  primary: Monitor,
  others: readonly Monitor[],
  spot: Spot | undefined,
): Monitor {
  return others.find(({ name }) => name !== null && name === spot?.monitor) ?? primary;
}

/**
 * Where a floating dock of `size` lies on `monitor`: at `spot`, or centred near the top without one.
 * It lies inside the work area.
 */
export function floating(
  monitor: Monitor,
  spot: Spot | undefined,
  { width, height }: Size,
): Required<Placement> {
  const { area, work } = monitor;
  const size = { width: Math.min(width, work.width), height };
  const top = { x: work.x + (work.width - size.width) / 2, y: work.y + FLOATING_GAP };
  const { x, y } = spot ?? spotAt(monitor, top, size);
  const inside = (at: number, from: number, room: number) =>
    Math.round(Math.max(from, Math.min(at, from + room)));
  const position = {
    x: inside(area.x + x * area.width, work.x, work.width - size.width),
    y: inside(area.y + y * area.height, work.y, work.height - height),
  };
  return { position, size };
}

/** Whether `point` is on the monitor `area` is all of. */
export function holds({ area }: Monitor, { x, y }: Position): boolean {
  return x >= area.x && x < area.x + area.width && y >= area.y && y < area.y + area.height;
}

/**
 * The edge of the work area of `primary` that the pointer, at `pointer` on that monitor, is at, or
 * beyond as over the taskbar: the nearest of them, in a corner.
 */
export function edgeAt({ work }: Monitor, { x, y }: Position): Edge | undefined {
  const away: [Edge, number][] = [
    ['left', x - work.x],
    ['right', work.x + work.width - x],
    ['top', y - work.y],
    ['bottom', work.y + work.height - y],
  ];
  const [nearest] = away.sort(([, a], [, b]) => a - b);
  return nearest !== undefined && nearest[1] < NEAR ? nearest[0] : undefined;
}

/**
 * Where a hidden dock goes: beyond `edge` of `primary`, but for a strip the pointer finds.
 * `undefined` where it cannot hide: where the work area stops short of the monitor's edge, as
 * beside the taskbar, or where one of the `others` monitors lies beyond the edge.
 */
export function parked(
  primary: Monitor,
  others: readonly Monitor[],
  edge: Edge,
  thick: number,
): Required<Placement> | undefined {
  if (!reaches(primary, edge)) {
    return undefined;
  }
  const hidden = beyond(along(primary, edge, thick), edge, thick - PEEK);
  const rect = { ...hidden.position, ...hidden.size };
  return others.some(({ area }) => overlaps(area, rect)) ? undefined : hidden;
}

/** Whether the work area of `monitor` reaches its `edge`. */
function reaches({ area, work }: Monitor, edge: Edge): boolean {
  switch (edge) {
    case 'left':
      return work.x === area.x;
    case 'right':
      return work.x + work.width === area.x + area.width;
    case 'top':
      return work.y === area.y;
    case 'bottom':
      return work.y + work.height === area.y + area.height;
  }
}

/** Whether two rectangles share any pixel. */
function overlaps(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}
