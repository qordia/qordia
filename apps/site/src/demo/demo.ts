/** What the demo shows, and what happens when somebody clicks in it. */
import { reactive } from 'vue';

import { DESKS, type DemoDesk, type Window } from './desks';
import { type Listener, type LiveDesk, startDesk } from './live';

const HEARERS = ['two', 'three'] as const;

/** The headline's name before anybody has picked one. */
export const OPENING = 'the same name';

interface Demo {
  desk: DemoDesk;
  /** The row picked in the first window. */
  picked: string;
  /** The row each listener shows. */
  shown: Record<Listener, string>;
  /** The user channel each window is on. */
  on: Record<Window, number>;
  /** What just happened, in words. */
  said: string;
  /** Counts what the first window says, to show each on the cord, or is 0 when that is past. */
  flash: number;
}

/** The demo, with what clicks in it do. */
export interface DemoControls {
  readonly demo: Demo;
  /** Starts the desk ahead of the first click. A failure shows with the click. */
  warm: () => void;
  open: (desk: DemoDesk) => Promise<void>;
  pick: (row: string) => Promise<void>;
  join: (window: Window, channel: number) => Promise<void>;
}

/** The desk as it opens: every window on channel 1, showing the first row. */
function opened(desk: DemoDesk): Demo {
  const { first, row, titles } = desk;
  return {
    desk,
    picked: first,
    shown: { two: first, three: first, headline: OPENING },
    on: { one: 1, two: 1, three: 1 },
    said: `All three windows are on channel 1. Click a ${row}, then put ${titles.two} on channel 2 and click another.`,
    flash: 0,
  };
}

/** What happened when the first window said `row`. */
function afterSaying({ desk: { titles }, on }: Demo, row: string, heard: Set<Listener>): string {
  const names = (windows: Window[]): string =>
    windows.map((window) => titles[window]).join(' and ');
  const got = HEARERS.filter((window) => heard.has(window));
  const missed = HEARERS.filter((window) => !heard.has(window));
  return [
    `${titles.one} said ${row} on channel ${String(on.one)}.`,
    got.length > 0 ? `${names(got)} heard it.` : '',
    missed.length > 0 ? `${names(missed)} missed it.` : '',
    heard.has('headline') ? '' : 'The headline is on channel 1, so it stayed.',
  ]
    .filter((sentence) => sentence !== '')
    .join(' ');
}

/** What happened when `window` moved to another channel. */
function afterJoining({ desk: { titles }, on }: Demo, window: Window): string {
  const moved = `${titles[window]} is on channel ${String(on[window])}.`;
  return window === 'one'
    ? `${moved} From now on it talks there.`
    : `${moved} From now on it hears only what is said there.`;
}

/** Runs what it is given one after another, and `failed` for what throws. */
function inTurn(failed: (error: unknown) => void): (act: () => Promise<void>) => Promise<void> {
  let queue = Promise.resolve();
  return (act) => (queue = queue.then(act).catch(failed));
}

/**
 * The demo. Its desk starts with the first click, or sooner if `warm` is called, and clicks wait
 * their turn behind it.
 */
export function createDemo(start: typeof startDesk = startDesk): DemoControls {
  const demo = reactive<Demo>(opened(DESKS[0]));
  const heard = new Set<Listener>();
  let live: Promise<LiveDesk> | undefined;

  function running(): Promise<LiveDesk> {
    live ??= start(demo.desk, (listener, row) => {
      heard.add(listener);
      demo.shown[listener] = row;
    });
    return live;
  }

  const turn = inTurn((error) => {
    console.error(error);
    live = undefined;
    Object.assign(demo, opened(demo.desk), {
      said: 'This page could not start Qordia, so its windows cannot hear each other. Click again to try once more.',
    });
  });

  return {
    demo,
    warm() {
      running().catch(() => {
        live = undefined;
      });
    },
    open: (desk) =>
      turn(async () => {
        Object.assign(demo, opened(desk));
        live = undefined;
        await running();
      }),
    pick: (row) =>
      turn(async () => {
        const desk = await running();
        // The other desk may have opened since the click.
        if (!demo.desk.rows.some(({ id }) => id === row)) return;
        heard.clear();
        await desk.say(row);
        demo.picked = row;
        demo.flash += 1;
        demo.said = afterSaying(demo, row, heard);
      }),
    join: (window, channel) =>
      turn(async () => {
        const desk = await running();
        if (demo.on[window] === channel) return;
        await desk.join(window, channel);
        demo.on[window] = channel;
        demo.flash = 0;
        demo.said = afterJoining(demo, window);
      }),
  };
}
