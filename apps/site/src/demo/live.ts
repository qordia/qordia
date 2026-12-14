/** The demo's desk on the real runtime, compiled to WebAssembly. */
import type { TestApp } from '@qordia/testing';

import { type DemoDesk, WINDOWS, type Window, manifest } from './desks';

export type Listener = Exclude<Window, 'one'> | 'headline';

/** A desk that runs. */
export interface LiveDesk {
  /** Has the first window broadcast `row`, and resolves once every window has had time to hear. */
  say(row: string): Promise<void>;
  /** Puts `window` on a user channel, as a click in the dock does. */
  join(window: Window, channel: number): Promise<void>;
}

const user = (channel: number): string => `fdc3.channel.${String(channel)}`;

/** The runtime answers in microtasks, all of which are done by the next task. */
const settled = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));

/**
 * Starts `desk`, with every window on channel 1. `heard` is told of each row a window hears.
 */
export async function startDesk(
  desk: DemoDesk,
  heard: (listener: Listener, row: string) => void,
): Promise<LiveDesk> {
  // The runtime is a megabyte, so it loads only for those who use the demo.
  const { createDesk } = await import('@qordia/testing');
  const running = await createDesk(manifest(desk));
  const apps = new Map<string, TestApp>();
  const app = (window: string): TestApp => {
    const found = apps.get(window);
    if (found === undefined) throw new Error(`the desk has no ${window}`);
    return found;
  };
  // Unlike `fdc3.joinUserChannel`, the dock's call does not bring what was last said there.
  const join = async (window: string, channel: number): Promise<void> => {
    const { instanceId } = await app(window).windows.current();
    await app(window).channels.join(instanceId, user(channel));
    await settled();
  };
  const say = async (row: string): Promise<void> => {
    await app('one').fdc3.broadcast(desk.context(row));
    await settled();
  };

  const { type } = desk.context(desk.first);
  for (const window of [...WINDOWS, 'headline'] as const) {
    apps.set(window, await running.connect(window));
    await join(window, 1);
    if (window === 'one') continue;
    await app(window).fdc3.addContextListener(type, (context) => {
      heard(window, context.name ?? '');
    });
  }
  return { say, join };
}
