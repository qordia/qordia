import type { Position } from '@qordia/module';

import type { Pull } from './drag';
import { labelled } from './parts';
import { AWAY, type Edge } from './place';
import type { OwnStrings } from './strings';

/** How far one press of an arrow key moves the dock, in logical pixels. */
const STEP = 16;
/** How far the pointer goes before it drags the dock, so a click leaves the dock on its edge. */
const SLOP = 4;
/** The edge each arrow key moves the dock towards. */
const ARROWS: Partial<Record<string, Edge>> = {
  ArrowLeft: 'left',
  ArrowRight: 'right',
  ArrowUp: 'top',
  ArrowDown: 'bottom',
};

/** What the grip moves. */
export interface Movable {
  /** The user drags the dock by the point `grab` of it, to where `pull` says. */
  drag(grab: Position, pull: Pull): void;
  /** They let it go, or something else took the pointer, so the dock goes back. */
  release(how: 'dropped' | 'taken'): void;
  /** Moves the dock `by` a step, off its edge if it is on one. */
  step(by: Position): void;
}

/**
 * Where the pointer is, by where the page's window is. That stays in the pixels of the window's own
 * monitor, where `screenX` is in those of the monitor under the pointer.
 */
function byWindow({ clientX, clientY }: PointerEvent): Position {
  return { x: window.screenX + clientX, y: window.screenY + clientY };
}

/**
 * The grip the dock is moved by: dragging it with the main button, or pressing an arrow key. The
 * arrows go the way they point on the screen, whichever way the page's text runs.
 */
export function grip(strings: OwnStrings, dock: Movable): HTMLButtonElement {
  const made = labelled('q-dock-grip', strings.text('moveDock'), () => undefined);
  /** The pointer that took hold, where, and whether it drags the dock. */
  let held:
    { id: number; screen: Position; own: Position; grab: Position; drags: boolean } | undefined;
  made.addEventListener('pointerdown', (event) => {
    if (event.button === 0 && held === undefined) {
      const { pointerId: id, screenX, screenY, clientX, clientY } = event;
      // From the bar's corner, which is not the window's while the dock's menu is open.
      const bar = made.parentElement?.getBoundingClientRect() ?? { x: 0, y: 0 };
      const grab = { x: clientX - bar.x, y: clientY - bar.y };
      held = { id, screen: { x: screenX, y: screenY }, own: byWindow(event), grab, drags: false };
      made.setPointerCapture(id);
    }
  });
  made.addEventListener('pointermove', (event) => {
    if (held?.id !== event.pointerId) {
      return;
    }
    const moved = { x: event.screenX - held.screen.x, y: event.screenY - held.screen.y };
    if (!held.drags && Math.hypot(moved.x, moved.y) < SLOP) {
      return;
    }
    held.drags = true;
    const own = byWindow(event);
    dock.drag(held.grab, { moved, beyond: { x: own.x - held.own.x, y: own.y - held.own.y } });
  });
  const release =
    (how: 'dropped' | 'taken') =>
    ({ pointerId }: PointerEvent): void => {
      if (held?.id !== pointerId) {
        return;
      }
      if (held.drags) {
        dock.release(how);
      }
      held = undefined;
    };
  made.addEventListener('pointerup', release('dropped'));
  made.addEventListener('pointercancel', release('taken'));
  // Another window can take the mouse with no `pointercancel`. After a `pointerup` this does nothing.
  made.addEventListener('lostpointercapture', release('taken'));
  made.addEventListener('keydown', (event) => {
    const edge = ARROWS[event.key];
    if (edge !== undefined) {
      event.preventDefault();
      const [dx, dy] = AWAY[edge];
      dock.step({ x: dx * STEP, y: dy * STEP });
    }
  });
  return made;
}
