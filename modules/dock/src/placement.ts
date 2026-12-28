import { type ModuleContext, type Monitor, QordiaError, type ReservedEdge } from '@qordia/module';
import { failures, serially } from '@qordia/ui-kit';

import { type Drag, type Shown, follow, plus } from './drag';
import { type Folder, folder } from './fold';
import type { Movable } from './grip';
import { type Hider, hider } from './hide';
import { type Bar, type Look, layOut, lengthOf, lookOf } from './look';
import {
  type Spot,
  THICKNESS,
  along,
  floating,
  keptAlong,
  monitorOf,
  parked,
  spotAt,
  spotOf,
} from './place';

export const failed = failures('the dock');

/** The state that keeps where the dock floats, on this computer as its monitors are. */
const PLACE = 'place';

/** What placing the dock keeps from one turn to the next. */
interface Placing {
  look: Look | undefined;
  /** Whether a setting changed since the dock read them. */
  stale: boolean;
  /** Whether the next turn shows the dock and asks for its strip again, and gives it the keyboard. */
  due: 'show' | 'focus' | undefined;
  /** Whether the desk keeps strips at all, which only Windows does. */
  keepsStrips: boolean;
  /** Where the dock floats, once the user has moved it, now or before the desk last closed. */
  at: Spot | undefined;
  /** Where it floated at its last turn that no drag took. */
  rest: Spot | undefined;
  /** Where its window is now, which a drag starts from. */
  shown: Shown;
  /** The user's drag of the dock, which goes before its settings. */
  drag: Drag | undefined;
  /** Whether machine policy locks the dock's position, so a drag cannot change it. */
  locked: boolean;
  /** Whether the dock can hide beyond its edge. */
  canHide: boolean;
}

/** The strip a dock that keeps its edge asks for, if it does. */
function stripOf({ position, reserve, autoHide, size }: Look): ReservedEdge | null {
  if (!reserve || autoHide || position === 'floating') {
    return null;
  }
  return { edge: position, thickness: THICKNESS[size] };
}

/** The size of the dock as it floats on `monitor`. */
function sizeOn({ work }: Monitor, bar: Bar, look: Look) {
  const height = THICKNESS[look.size];
  // A dock with no buttons is a square.
  return { width: Math.max(lengthOf(bar, work.width), height), height };
}

/**
 * Where the dock goes on `monitors` as `look` says: floating, at `at`, or along its edge, on the strip
 * the desk has `kept` for it, or beyond it if `hidden`. Says too on which monitor, and whether it can
 * hide there.
 */
function spot(
  monitors: Monitor[],
  bar: Bar,
  look: Look,
  at: Spot | undefined,
  { hidden = false, kept = false } = {},
) {
  const [primary, ...others] = monitors;
  if (primary === undefined) {
    return undefined;
  }
  if (look.position === 'floating') {
    const monitor = monitorOf(primary, others, at);
    const size = sizeOn(monitor, bar, look);
    const placed = floating(monitor, at, size);
    const now = at ?? spotAt(monitor, placed.position, size);
    return { monitor, placed, canHide: false, at: now };
  }
  const thick = THICKNESS[look.size];
  if (kept) {
    const placed = keptAlong(primary, look.position, thick);
    return { monitor: primary, placed, canHide: false, at: undefined };
  }
  const away = parked(primary, others, look.position, thick);
  const placed = hidden && away ? away : along(primary, look.position, thick);
  return { monitor: primary, placed, canHide: away !== undefined, at: undefined };
}

/** Where the user left the dock before the desk last closed, if they had moved it. */
export function placeLeft({ state }: ModuleContext): Promise<Spot | undefined> {
  return state.get(PLACE).then(spotOf, (error: unknown) => {
    failed('read where it was')(error);
    return undefined;
  });
}

/** The dock's settings, read again if one changed since. */
async function fresh(ctx: ModuleContext, state: Placing): Promise<Look> {
  if (state.stale || state.look === undefined) {
    state.stale = false;
    // A setting that cannot be read is read again next turn.
    state.look = await lookOf(ctx).catch((error: unknown) => {
      state.stale = true;
      throw error;
    });
  }
  return state.look;
}

/**
 * Answers whether the desk keeps the strip that `look` asks for, once it has asked for it again if it
 * `asks`: the desk then puts the dock there.
 */
async function keeps(
  { module, window }: ModuleContext,
  state: Placing,
  look: Look,
  asks: boolean,
): Promise<boolean> {
  const strip = stripOf(look);
  if (asks) {
    state.keepsStrips =
      module.permissions.includes('screen.reserve') && (await window.reserveEdge(strip));
  }
  return strip !== null && state.keepsStrips;
}

/**
 * Puts a dock that keeps its edge back on its strip once its menu has closed, and answers whether it did.
 * The desk puts it there too as the dock asks for its strip again, but holds nothing still as it does.
 */
async function returns(bar: Bar, { shown }: Placing, look: Look, folding: Folder) {
  if (!folding.closes || !shown.kept) {
    return false;
  }
  await folding.fold((monitors) => spot(monitors, bar, look, undefined, { kept: true }));
  return true;
}

/** One turn of placing the dock as its settings say: see `placement`. */
async function turn(
  ctx: ModuleContext,
  bar: Bar,
  state: Placing,
  hiding: Hider,
  folding: Folder,
): Promise<void> {
  const { window } = ctx;
  const { due } = state;
  state.due = undefined;
  const now = await fresh(ctx, state);
  layOut(bar, now, state.locked);
  if (due !== undefined) {
    // A dock that shows comes out, and hides again once the pointer is away.
    hiding.reveal();
  }
  const returned = await returns(bar, state, now, folding);
  const kept = await keeps(ctx, state, now, due !== undefined || returned);
  // A dock nobody moved stays in the middle, but holds still as the user presses its buttons.
  let at = kept ? undefined : (state.at ?? (document.hasFocus() ? state.rest : undefined));
  const find = (monitors: Monitor[]) => {
    const found = spot(monitors, bar, now, at, { hidden: hiding.hidden, kept });
    state.canHide = found?.canHide ?? state.canHide;
    at = found?.at;
    return found;
  };
  const show = async () => {
    if (due !== undefined) {
      await window.show({ focus: due === 'focus' });
    }
  };
  if (folding.opens) {
    // The desk puts a dock that keeps its edge back on it as it shows.
    await show();
    await folding.unfold(now.position, find);
  } else {
    if (!kept) {
      await (folding.closes
        ? folding.fold(find)
        : window.place((monitors) => find(monitors)?.placed));
    }
    folding.folded();
    await show();
  }
  state.rest = at;
  state.shown = { where: now.position, at, kept };
}

/**
 * Places the dock where `drag` has it, whatever its settings say: on its own monitor until it is
 * `dropped`, so that its window is moved once for each step.
 */
async function move(
  ctx: ModuleContext,
  bar: Bar,
  state: Placing,
  drag: Drag,
  dropped: boolean,
): Promise<void> {
  const look = await fresh(ctx, state);
  const [primary, ...others] = await ctx.window.monitors();
  if (primary === undefined) {
    return;
  }
  const floats: Look = { ...look, position: 'floating' };
  layOut(bar, floats, state.locked);
  const here = monitorOf(primary, others, state.shown.at);
  const size = sizeOn(here, bar, floats);
  const at = follow(primary, others, drag, { ...state.shown, here, size }, dropped);
  await (dropped
    ? ctx.window.place((monitors) => spot(monitors, bar, floats, at)?.placed)
    : ctx.window.setBounds(floating(here, at, size)));
  state.shown = { where: 'floating', at, kept: false };
}

/**
 * Has the dock stay where the user let it go: along the edge they let it go at, which its setting then
 * says, or floating. Answers whether it is in its place, as it was floating before too.
 */
async function land({ settings }: ModuleContext, state: Placing, drag: Drag) {
  const before = state.look?.position;
  const to = drag.edge ?? 'floating';
  if (to !== before) {
    await settings.set('position', to).catch((error: unknown) => {
      if (QordiaError.from(error).code !== 'permission_denied') {
        throw error;
      }
      // The dock goes back, and has no grip while it is on an edge.
      state.locked = true;
    });
  }
  return to === 'floating' && before === 'floating';
}

/**
 * One turn of placing the dock as the user drags it. Once they let go it stays there, which it
 * `remember`s, or takes its place by `relook`, as its settings then say.
 */
async function carry(
  ctx: ModuleContext,
  bar: Bar,
  state: Placing,
  drag: Drag,
  { remember, relook }: Record<'remember' | 'relook', () => void>,
): Promise<void> {
  // As it is now: if they let go while the dock moves, it takes another turn.
  const { dropped } = drag;
  if (!dropped) {
    await move(ctx, bar, state, drag, dropped);
    return;
  }
  let placed = false;
  try {
    await move(ctx, bar, state, drag, dropped);
    if (drag.edge === undefined) {
      state.at = state.shown.at;
      remember();
    }
    placed = await land(ctx, state, drag);
  } finally {
    if (state.drag === drag) {
      state.drag = undefined;
    }
    if (!placed) {
      relook();
    }
  }
}

/**
 * Places the dock as its settings say, floating at `at` if the user left it there, or where the user
 * drags it, one turn at a time, so a change of screen cannot place it as it takes its place. It reads
 * the settings at its first turn and at the first after `relook` or `relayOut`. Answers what to call
 * to place it again: `settle` where it is; `arrange`, and `relook` once a setting that places it
 * changed, to show it too and ask for its strip again; and `enter` to give it the keyboard as well. The
 * grip moves it by `movable`.
 */
export function placement(ctx: ModuleContext, bar: Bar, at: Spot | undefined) {
  const state: Placing = {
    look: undefined,
    stale: true,
    due: undefined,
    keepsStrips: false,
    at,
    rest: undefined,
    shown: { where: 'floating', kept: false },
    drag: undefined,
    locked: false,
    canHide: false,
  };
  const hiding = hider(
    () => state.canHide && state.look?.autoHide === true,
    () => {
      settle();
    },
  );
  const folding = folder(ctx.window, bar.apps.menu);
  const remember = serially(
    () => ctx.state.set(PLACE, state.at, { sensitive: true }),
    failed('remember its place'),
  );
  const settle = serially(async () => {
    try {
      const { drag } = state;
      if (drag) {
        await carry(ctx, bar, state, drag, { remember, relook });
        folding.folded();
      } else {
        await turn(ctx, bar, state, hiding, folding);
      }
    } finally {
      bar.main.classList.toggle('q-dock-lands', state.drag?.lands === true);
    }
  }, failed('take its place'));
  const arrange = (): void => {
    state.due ??= 'show';
    settle();
  };
  const enter = (): void => {
    state.due = 'focus';
    settle();
  };
  const relayOut = (): void => {
    state.stale = true;
    settle();
  };
  const relook = (): void => {
    state.stale = true;
    arrange();
  };
  return { settle, arrange, enter, relook, relayOut, movable: movable(state, settle, arrange) };
}

/** What the grip does to the dock of `state`, which then has to `settle`, or to `arrange` to go back. */
function movable(state: Placing, settle: () => void, arrange: () => void): Movable {
  const none = { x: 0, y: 0 };
  return {
    drag(grab, pull) {
      if (state.drag?.dropped === false) {
        state.drag.pull = pull;
      } else {
        state.drag = { grab, pull, snaps: !state.locked, dropped: false };
      }
      settle();
    },
    release(how) {
      if (how === 'taken') {
        state.drag = undefined;
        arrange();
      } else if (state.drag !== undefined) {
        state.drag.dropped = true;
        settle();
      }
    },
    step(by) {
      const { drag } = state;
      if (drag?.dropped === false) {
        return;
      }
      if (drag && !drag.from) {
        // The dock has yet to take its last step, and takes this one with it.
        drag.pull = { ...drag.pull, moved: plus(drag.pull.moved, by) };
        return;
      }
      state.drag = {
        grab: none,
        pull: { moved: by, beyond: none },
        snaps: false,
        dropped: true,
      };
      settle();
    },
  };
}
