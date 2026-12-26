import type { Monitor, Position, Size } from '@qordia/module';

import {
  AWAY,
  type Edge,
  type Spot,
  type Where,
  along,
  edgeAt,
  floating,
  holds,
  spotAt,
} from './place';

/** How far the pointer is from where it took hold of the dock. */
export interface Pull {
  /** On the dock's monitor. Off it, it is in the pixels of the monitor under the pointer. */
  readonly moved: Position;
  /** Beyond the dock's monitor, in the pixels of that monitor. */
  readonly beyond: Position;
}

/** The user's drag of the dock, from when they move it until the dock is where they let it go. */
export interface Drag {
  /** Where they took hold of the dock, from its corner. */
  grab: Position;
  pull: Pull;
  /** Whether it goes along an edge they let it go at: not by the arrow keys. */
  readonly snaps: boolean;
  /** Whether they let go. */
  dropped: boolean;
  /** Where the dock's corner was as the drag began, once `follow` ran. */
  from?: Position;
  /** The edge the pointer is at, which the dock goes along if they let go. */
  edge?: Edge | undefined;
  /** Whether letting go takes the dock elsewhere than where it floats now. */
  lands?: boolean;
}

/** Where the dock's window is. */
export interface Shown {
  /** Along an edge, or floating at `at`. */
  readonly where: Where;
  readonly at?: Spot | undefined;
  /** Whether the desk keeps the edge for it, which is then outside the work area. */
  readonly kept: boolean;
}

/** The dock that a drag moves. */
export interface Dragged extends Shown {
  /** The monitor it is on. */
  readonly here: Monitor;
  /** Its size as it floats there. */
  readonly size: Size;
}

export const plus = (a: Position, b: Position): Position => ({ x: a.x + b.x, y: a.y + b.y });

/**
 * Where the dock floats as `drag` moves it. It keeps up with the pointer on its own monitor. Off it
 * the dock waits, and goes to the pointer's monitor once it is `dropped`: a window that crosses
 * between monitors of different scales changes what the pointer's pixels are.
 */
export function follow(
  primary: Monitor,
  others: readonly Monitor[],
  drag: Drag,
  dock: Dragged,
  dropped: boolean,
): Spot {
  const { here, size } = dock;
  const from = (drag.from ??= start(primary, drag, dock));
  const corner = plus(from, drag.pull.moved);
  const pointer = plus(corner, drag.grab);
  const there = plus(plus(from, drag.pull.beyond), drag.grab);
  const over = holds(here, pointer)
    ? undefined
    : [primary, ...others].find((monitor) => monitor !== here && holds(monitor, there));
  drag.edge = landing(primary, over ?? here, drag, over ? there : pointer);
  drag.lands = over !== undefined || drag.edge !== undefined;
  if (over === undefined) {
    return spotAt(here, corner, size);
  }
  return dropped ? across(over, there, drag, dock) : (dock.at ?? spotAt(here, from, size));
}

/** The edge that `drag` has the dock go along, with the pointer at `pointer` on the monitor `on`. */
function landing(primary: Monitor, on: Monitor, drag: Drag, pointer: Position): Edge | undefined {
  return drag.snaps && on === primary ? edgeAt(primary, pointer) : undefined;
}

/** Where the dock goes on the monitor `over`, let go with the pointer at `pointer` there. */
function across(over: Monitor, pointer: Position, { grab }: Drag, { here, size }: Dragged): Spot {
  // How much larger it is there, in the pixels of the monitor it comes from.
  const scale = over.dpi / here.dpi;
  const corner = { x: pointer.x - grab.x * scale, y: pointer.y - grab.y * scale };
  return spotAt(over, corner, { width: size.width * scale, height: size.height * scale });
}

/** Where the corner of the floating dock is as `drag` begins, so that it lies under the pointer. */
function start(primary: Monitor, drag: Drag, dock: Dragged): Position {
  const { where, at, kept, here, size } = dock;
  if (where === 'floating') {
    return floating(here, at, size).position;
  }
  const thick = size.height;
  const docked = along(primary, where, thick);
  const [dx, dy] = kept ? AWAY[where] : [0, 0];
  const corner = plus(docked.position, { x: dx * thick, y: dy * thick });
  if (drag.grab.x <= size.width) {
    return corner;
  }
  // The grip is at the far end of a bar whose buttons run from the right.
  const shorter = docked.size.width - size.width;
  drag.grab = plus(drag.grab, { x: -shorter, y: 0 });
  return plus(corner, { x: shorter, y: 0 });
}
