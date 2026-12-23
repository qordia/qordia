/** The demo's desk on the real runtime, compiled to WebAssembly. */
import type { Context } from '@finos/fdc3-context';
import type { TestApp } from '@qordia/testing';

import { AGENT, type DemoDesk, PAGE, type Window, appIn, manifest } from './desks';

export type Listener = Exclude<Window, 'one'> | 'page';

/** What a window hears: the context, and what the runtime says of who sent it and when. */
export interface Message {
  context: Context;
  metadata: unknown;
}

/** What the runtime answered when the agent used a tool. */
export interface Answer {
  tool: string;
  refused: boolean;
  text: string;
}

/** A desk that runs. */
export interface LiveDesk {
  /** Has the first window broadcast `row`, and resolves once every window has had time to hear. */
  say(row: string): Promise<void>;
  /** Puts `window` on a user channel, as a click in the dock does. */
  join(window: Window, channel: number): Promise<void>;
  /** Uses `tool` as the desk's agent. */
  ask(tool: string): Promise<Answer>;
}

const user = (channel: number): string => `fdc3.channel.${String(channel)}`;

/** The runtime answers in microtasks, all of which are done by the next task. */
const settled = (): Promise<void> => new Promise((resolve) => setTimeout(resolve));

/**
 * Starts `desk`, with every window, the page and the agent on channel 1. `heard` is told of each
 * message a window or the page hears.
 */
export async function startDesk(
  desk: DemoDesk,
  heard: (listener: Listener, message: Message) => void,
): Promise<LiveDesk> {
  // The runtime is a megabyte, so it loads only for those who use the demo.
  const [{ createDesk }, { QordiaError }] = await Promise.all([
    import('@qordia/testing'),
    import('@qordia/protocol'),
  ]);
  const running = await createDesk(manifest(desk));
  // Unlike `fdc3.joinUserChannel`, the dock's call does not bring what was last said there.
  const move = async (app: TestApp, channel: number): Promise<void> => {
    const { instanceId } = await app.windows.current();
    await app.channels.join(instanceId, user(channel));
    await settled();
  };

  const { type } = desk.context(desk.first);
  const connect = async (appId: string, listener?: Listener): Promise<TestApp> => {
    const app = await running.connect(appId);
    await move(app, 1);
    if (listener !== undefined) {
      await app.fdc3.addContextListener(type, (context, metadata) => {
        heard(listener, { context, metadata });
      });
    }
    return app;
  };
  const windows = {
    one: await connect(appIn(desk, 'one')),
    two: await connect(appIn(desk, 'two'), 'two'),
    three: await connect(appIn(desk, 'three'), 'three'),
  };
  await connect(PAGE, 'page');
  const { agent, fdc3 } = await running.connect(AGENT);
  await fdc3.joinUserChannel(user(1));

  const say = async (row: string): Promise<void> => {
    await windows.one.fdc3.broadcast(desk.context(row));
    await settled();
  };
  // The desk opens with its first row picked, so that is what the agent finds on the channel.
  await say(desk.first);

  return {
    say,
    join: (window, channel) => move(windows[window], channel),
    async ask(tool) {
      const input = tool === 'open_app' ? { appId: appIn(desk, 'two') } : {};
      try {
        const answer = await agent.call(tool, input);
        return { tool, refused: false, text: JSON.stringify(answer, null, 2) };
      } catch (error) {
        if (!(error instanceof QordiaError)) throw error;
        return { tool, refused: true, text: `${error.code}: ${error.message}` };
      }
    },
  };
}
