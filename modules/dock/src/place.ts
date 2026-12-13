import type { Monitor, Placement, Position, Rect, ReservedEdge } from '@qordia/module';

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
/** How long a floating dock is, at most, in logical pixels. */
const FLOATING_LENGTH = 600;
/** How far a floating dock starts from the top of the work area. */
const FLOATING_GAP = 12;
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

/**
 * Where a floating dock `thick` pixels deep lies: at `at` if given, else centred near the top of
 * the work area of `primary`, and always inside that work area.
 */
export function floating(
  { work }: Monitor,
  at: Position | undefined,
  thick: number,
): Required<Placement> {
  const size = { width: Math.min(FLOATING_LENGTH, work.width), height: thick };
  const wanted = at ?? { x: work.x + (work.width - size.width) / 2, y: work.y + FLOATING_GAP };
  const within = (value: number, start: number, room: number) =>
    Math.min(Math.max(value, start), start + Math.max(0, room));
  const position = {
    x: within(wanted.x, work.x, work.width - size.width),
    y: within(wanted.y, work.y, work.height - size.height),
  };
  return { position, size };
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
  const shown = along(primary, edge, thick);
  const away = thick - PEEK;
  const [dx, dy] = AWAY[edge];
  const { x, y } = shown.position;
  const hidden = { position: { x: x + dx * away, y: y + dy * away }, size: shown.size };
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
