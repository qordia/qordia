/**
 * Runs apps and modules against the real Qordia runtime, compiled to WebAssembly, without the
 * shell: in Vitest, Jest or a browser test runner.
 *
 * @packageDocumentation
 */
import type { DesktopAgent } from '@finos/fdc3-standard';
import { type ModuleDefinition, runModule } from '@qordia/module';
import { type Platform, createPlatform } from '@qordia/platform';
import {
  type Catalog,
  type Connection,
  type DeskEvent,
  type Ipc,
  type ModuleManifest,
  type Monitor,
  type PlatformError,
  type PlatformManifest,
  QordiaError,
  createConnection,
  installConnection,
} from '@qordia/protocol';
import {
  type AgentMessage,
  type ChooseIntent,
  QordiaMessaging,
  askUser,
  createDesktopAgent,
} from '@qordia/sdk-fdc3';

import { Desk } from '../wasm/agent.js';
import type { Approval, ApprovalAnswer } from './approval';
import { deskCall, loadRuntime, now } from './runtime';

export type { Approval, ApprovalAnswer } from './approval';

/** A desk with the apps of one manifest. */
export interface TestDesk {
  /** Opens a window of `appId`, as the desk's user would. */
  connect(appId: string): Promise<TestApp>;
  /**
   * The notifications the operating system showed, oldest first, including those that waited
   * for a notification center until now.
   */
  readonly systemNotifications: readonly SystemNotification[];
  /**
   * Changes the desk's monitors, the primary one first, in physical pixels as the system has
   * them, and lets the change settle, so modules hear of it as they do in the runtime. The desk
   * starts with one monitor of 1920 by 1080 at 96 dpi, with no taskbar.
   */
  setMonitors(monitors: Monitor[]): void;
  /**
   * Has the system ask for what `look` turns on, as its user would, and lets the desk see it, so
   * pages hear of the look the desk then shows. The desk starts with a system that asks for none.
   */
  setSystemLook(look: SystemLook): void;
}

/** What the operating system asks apps to look like. */
export interface SystemLook {
  /** Dark rather than light. */
  dark?: boolean;
  highContrast?: boolean;
  reducedMotion?: boolean;
}

/** A notification as the operating system shows it: without buttons. */
export interface SystemNotification {
  title: string;
  body: string;
}

/** An app in a window of its own, with what its page gets. */
export interface TestApp extends Platform {
  /** Its `window.fdc3`. */
  fdc3: DesktopAgent;
  /**
   * Makes the test's page this app's page: `window.fdc3` and `@qordia/platform` are this app's,
   * for components under test.
   */
  install(): Promise<void>;
}

/** How a test desk behaves. */
export interface DeskOptions {
  /**
   * Called for each app another app starts, such as with `fdc3.open`, so the test can add the
   * listeners the real app would. Without it, the app connects and does nothing else.
   */
  onLaunch?: (appId: string, app: TestApp) => void | Promise<void>;
  /**
   * Picks the app or instance to handle an intent when the agent leaves the choice to the user,
   * as the user would. Without it, the desk's intent resolver module asks, as in the runtime, and
   * a desk without one cancels.
   */
  chooseIntent?: ChooseIntent;
  /**
   * The desk's modules, each as if its package were installed, with no ceiling: the desk's own
   * `modules` are not loaded. Their windows open as the desk starts, and again for each new
   * session, and `createDesk` resolves once each has activated.
   */
  modules?: TestModule[];
  /**
   * Starts the desk as `--dev` does, so that a module granted `desk.inspect` may inspect it. It
   * runs only the modules given: unlike `--dev`, it adds no inspector.
   */
  dev?: boolean;
  /**
   * What machine policy locks, as its `LockedSettings` lists them: a setting's id such as
   * `qordia.dock.position`, a command's id for its key, or a prefix such as `qordia.dock.*`.
   */
  locked?: string[];
  /**
   * The desk's strings, as its string packages give them: by locale, each a catalog of strings by
   * the id of the module that shows it and the string's name, such as
   * `{ fr: { 'acme.toasts.title': 'Notifications' } }`. The setting `qordia.desk.locale` offers
   * their locales.
   */
  strings?: Record<string, Catalog>;
  /** The system's locale, such as `fr-CA`, which modules show while the setting is `system`. */
  locale?: string;
  /**
   * Answers, as the user would, each time an agent wants to do something that the user approves.
   * Without it nobody is there to approve anything, and the desk refuses it.
   */
  approve?: (approval: Approval) => ApprovalAnswer | Promise<ApprovalAnswer>;
}

/** A module of a test desk. */
export interface TestModule {
  /** Its `qordia-module.json`. */
  manifest: ModuleManifest;
  /** Its code, as its script passes it to `defineModule`. */
  definition: ModuleDefinition;
}

/** What the runtime did with one input. */
interface Done {
  messages: { to: string; message: AgentMessage }[];
  events: { to: string[]; event: DeskEvent }[];
  launches: Launch[];
  /** The module windows whose pages start again, as the runtime loaded them again. */
  reloads: string[];
  /** The calls it answered, by number. */
  answers: [number, Answer][];
  notifications: [string, string][];
  approvals: (Approval & { id: string })[];
}

type Answer = { Ok: unknown } | { Err: PlatformError };

/** A window the runtime opened: an app's, or with `module`, a module's. */
interface Launch {
  instanceId: string;
  appId: string;
  module: boolean;
}

/** What the page in a window gets. */
interface Page {
  connection: Connection;
  fdc3: DesktopAgent;
}

/** How often the runtime hears that time has passed, in milliseconds. */
const TICK = 100;

/**
 * A desk for the apps of `manifest`, the platform manifest (`qordia.json`). Relative URLs in it
 * resolve as for a manifest served over https. If users sign in to the desk, one has, with the id
 * `alice`, and apps get a token for any scopes they declare. Rejects if a module fails to
 * activate.
 */
export async function createDesk(
  manifest: PlatformManifest,
  options: DeskOptions = {},
): Promise<TestDesk> {
  await loadRuntime();
  const { locked, strings, locale, dev, approve } = options;
  const modules = JSON.stringify((options.modules ?? []).map((module) => module.manifest));
  const desk = new WasmDesk(
    deskCall(
      () =>
        new Desk(
          JSON.stringify(manifest),
          modules,
          JSON.stringify({ locked, strings, locale, dev, approves: approve !== undefined }),
          now(),
        ),
    ),
    options,
  );
  await desk.start();
  return desk;
}

class WasmDesk implements TestDesk {
  readonly #desk: Desk;
  readonly #options: DeskOptions;
  readonly #agents = new Map<string, QordiaMessaging>();
  /** Where each page that watches events gets them. */
  readonly #watchers = new Map<string, (event: unknown) => void>();
  readonly #answers = new Map<number, Answer>();
  /** The page in each module window: its module, and once it has started, what ends it. */
  readonly #modulePages = new Map<string, { moduleId: string; started: Promise<() => void> }>();
  readonly #systemNotifications: SystemNotification[] = [];
  #calls = 0;

  constructor(desk: Desk, options: DeskOptions) {
    this.#desk = desk;
    this.#options = options;
  }

  get systemNotifications(): readonly SystemNotification[] {
    this.#deliver(deskCall(() => this.#desk.tick(now())));
    return this.#systemNotifications;
  }

  setMonitors(monitors: Monitor[]): void {
    this.#deliver(deskCall(() => this.#desk.plug(JSON.stringify(monitors), now())));
  }

  setSystemLook({ dark = false, highContrast = false, reducedMotion = false }: SystemLook): void {
    this.#deliver(deskCall(() => this.#desk.look(dark, highContrast, reducedMotion, now())));
  }

  async connect(appId: string): Promise<TestApp> {
    return this.#app(
      deskCall(() => this.#desk.open(appId)),
      appId,
    );
  }

  /** Starts the desk, and resolves once the modules whose windows it opened have activated. */
  async start(): Promise<void> {
    const { launches } = JSON.parse(deskCall(() => this.#desk.start())) as Done;
    await Promise.all(launches.map((launch) => this.#run(launch)));
  }

  async #app(instanceId: string, appId: string): Promise<TestApp> {
    const { connection, fdc3 } = await this.#page(instanceId, appId);
    const install = (): Promise<void> => {
      installConnection(connection);
      Object.assign(globalThis, { fdc3 });
      // A test may run without a DOM, where nothing waits for the event.
      if ('dispatchEvent' in globalThis) {
        globalThis.dispatchEvent(new Event('fdc3Ready'));
      }
      return Promise.resolve();
    };
    return { ...createPlatform(connection), fdc3, install };
  }

  async #module(instanceId: string, moduleId: string): Promise<() => void> {
    const page = await this.#page(instanceId, moduleId);
    const module = this.#options.modules?.find(({ manifest }) => manifest.id === moduleId);
    if (module === undefined) {
      throw new Error(`the test desk has no module ${moduleId}`);
    }
    return runModule(module.definition, page.connection, page.fdc3);
  }

  /**
   * Starts the page in the module window of `instanceId` again, as the runtime loaded it again,
   * once the page before it has started, and ends that one.
   */
  #reload(instanceId: string): Promise<void> {
    const before = this.#modulePages.get(instanceId);
    if (before === undefined) {
      return Promise.reject(new Error(`the test desk has no module window ${instanceId}`));
    }
    const { moduleId, started } = before;
    return this.#keep(
      instanceId,
      moduleId,
      started.then((end) => {
        end();
        return this.#module(instanceId, moduleId);
      }),
    );
  }

  /** Keeps the page in the module window of `instanceId`, starting as `started`. */
  #keep(instanceId: string, moduleId: string, started: Promise<() => void>): Promise<void> {
    const ended = (): void => undefined;
    this.#modulePages.set(instanceId, { moduleId, started: started.catch(() => ended) });
    return started.then(ended);
  }

  /**
   * The page in the window of `instanceId`, of `appId`, once it has joined the agent. A page loaded
   * again is new: what the page before it watched is gone.
   */
  async #page(instanceId: string, appId: string): Promise<Page> {
    this.#watchers.delete(instanceId);
    const joined = deskCall(() => this.#desk.connect(instanceId, now()));
    const ipc = this.#ipc(instanceId);
    const messaging = new QordiaMessaging({ appId, instanceId }, (message) =>
      ipc.invoke('fdc3_post', { message }),
    );
    this.#agents.set(instanceId, messaging);
    this.#deliver(joined);
    const fdc3 = createDesktopAgent(messaging, this.#options.chooseIntent ?? askUser(ipc));
    await fdc3.connect();
    return { connection: createConnection(ipc), fdc3 };
  }

  /** What carries the calls of the page in the window of `instanceId`. */
  #ipc(instanceId: string): Ipc {
    return {
      invoke: async <T>(command: string, args: Record<string, unknown> = {}) => {
        if (command === 'watch_events') {
          this.#watchers.set(instanceId, args['channel'] as (event: unknown) => void);
          return undefined as T;
        }
        const answer = await this.#call(instanceId, command, JSON.stringify(args));
        if ('Ok' in answer) {
          return answer.Ok as T;
        }
        throw QordiaError.from(answer.Err);
      },
      channel: (onMessage) => onMessage,
    };
  }

  async #call(instanceId: string, command: string, args: string): Promise<Answer> {
    const call = this.#calls++;
    this.#deliver(deskCall(() => this.#desk.call(call, instanceId, command, args, now())));
    for (;;) {
      const answer = this.#answers.get(call);
      if (answer) {
        this.#answers.delete(call);
        return answer;
      }
      await new Promise((resolve) => setTimeout(resolve, TICK));
      this.#deliver(deskCall(() => this.#desk.tick(now())));
    }
  }

  /** Delivers what the runtime sent, once it is done with the input that led to it. */
  #deliver(json: string): void {
    const done = JSON.parse(json) as Done;
    for (const { to, message } of done.messages) {
      this.#agents.get(to)?.receive(message);
    }
    for (const { to, event } of done.events) {
      for (const instanceId of to) {
        this.#watchers.get(instanceId)?.(event);
      }
    }
    const starts = [
      ...done.launches.map((launch) => [launch.appId, this.#run(launch)] as const),
      ...done.reloads.map((instanceId) => [instanceId, this.#reload(instanceId)] as const),
    ];
    for (const [what, started] of starts) {
      started.catch((error: unknown) => {
        console.error(`Qordia: the test desk could not start ${what}`, error);
      });
    }
    for (const [call, answer] of done.answers) {
      this.#answers.set(call, answer);
    }
    for (const [title, body] of done.notifications) {
      this.#systemNotifications.push({ title, body });
    }
    for (const approval of done.approvals) {
      this.#approve(approval).catch((error: unknown) => {
        console.error(`Qordia: the test desk got no answer to: ${approval.wants}`, error);
      });
    }
  }

  /** Has the test answer `approval`: no if it fails to. */
  async #approve({ id, ...approval }: Approval & { id: string }): Promise<void> {
    let answer: ApprovalAnswer = 'deny';
    try {
      answer = (await this.#options.approve?.(approval)) ?? answer;
    } finally {
      this.#deliver(deskCall(() => this.#desk.answer(id, answer, now())));
    }
  }

  /** Runs the page of a window the runtime opened. */
  #run({ instanceId, appId, module }: Launch): Promise<void> {
    if (module) {
      return this.#keep(instanceId, appId, this.#module(instanceId, appId));
    }
    return this.#launch(instanceId, appId);
  }

  async #launch(instanceId: string, appId: string): Promise<void> {
    const app = await this.#app(instanceId, appId);
    await this.#options.onLaunch?.(appId, app);
  }
}
