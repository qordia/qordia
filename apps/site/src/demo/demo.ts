/** What the demo shows, and what happens when somebody clicks in it. */
import { reactive } from 'vue';

import { DESKS, type DemoDesk, type Window } from './desks';
import { type Answer, type Listener, type LiveDesk, type Message, startDesk } from './live';

const HEARERS = ['two', 'three', 'page'] as const;
const LIST = new Intl.ListFormat('en-GB');

interface Demo {
  desk: DemoDesk;
  /** The row picked in the first window. */
  picked: string;
  /** The row each window that listens shows. */
  shown: Record<Exclude<Window, 'one'>, string>;
  /** What the page last heard, if it has heard anything. */
  heard: Message | undefined;
  /** What the runtime last answered the agent. */
  answer: Answer | undefined;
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
  /** Uses a tool as the desk's agent. */
  ask: (tool: string) => Promise<void>;
}

/** The desk as it opens: every window on channel 1, showing the first row. */
function opened(desk: DemoDesk): Demo {
  const { first, row, titles } = desk;
  return {
    desk,
    picked: first,
    shown: { two: first, three: first },
    heard: undefined,
    answer: undefined,
    on: { one: 1, two: 1, three: 1 },
    said: `Every window is on channel 1. Click a ${row}, then put ${titles.two} on channel 2 and click another.`,
    flash: 0,
  };
}

/** What happened when the first window said `row`. */
function afterSaying({ desk: { titles }, on }: Demo, row: string, heard: Set<Listener>): string {
  const names = { ...titles, page: 'this page' };
  const did = (listeners: Listener[], what: string): string[] => {
    const all = LIST.format(listeners.map((listener) => names[listener]));
    return listeners.length > 0
      ? [`${all.charAt(0).toUpperCase()}${all.slice(1)} ${what} it.`]
      : [];
  };
  return [
    `${titles.one} said ${row} on channel ${String(on.one)}.`,
    ...did(
      HEARERS.filter((listener) => heard.has(listener)),
      'heard',
    ),
    ...did(
      HEARERS.filter((listener) => !heard.has(listener)),
      'missed',
    ),
  ].join(' ');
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
    live ??= start(demo.desk, (listener, message) => {
      heard.add(listener);
      if (listener === 'page') demo.heard = message;
      else demo.shown[listener] = message.context.name ?? '';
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
    ask: (tool) =>
      turn(async () => {
        const desk = await running();
        demo.answer = await desk.ask(tool);
      }),
  };
}
