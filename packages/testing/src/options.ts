/** What a test gives its desk, and what it gets. */
import type { DesktopAgent } from '@finos/fdc3-standard';
import type { ModuleDefinition } from '@qordia/module';
import type { Platform } from '@qordia/platform';
import type { Catalog, ModuleManifest, Monitor } from '@qordia/protocol';
import type { ChooseIntent } from '@qordia/sdk-fdc3';

import type { Approval, ApprovalAnswer } from './approval';

/** A desk with the apps of one manifest. */
export interface TestDesk {
  /**
   * Opens a window of `appId`, as the desk's user would. An app of `type` `other`, or a native one that
   * speaks FDC3, joins as its program would with `@qordia/node`: if it is an agent, the desk asks its user to let it in.
   */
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

/** An app in a window of its own, or a program, with what its page or program gets. */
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
   * `modules` and `extensions` are not loaded. Their windows open as the desk starts, and again for each new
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
  /**
   * Answers what agents send through `gateway.fetch`, as the models and MCP servers of the
   * manifest's `endpoints` would. Each request is as such a server gets it, signed in: with the key
   * `test` where the endpoint wants one. Without it, no server can be reached.
   */
  endpoints?: (request: Request) => Response | Promise<Response>;
}

/** A module of a test desk. */
export interface TestModule {
  /** Its `qordia-module.json`. */
  manifest: ModuleManifest;
  /** Its code, as its script passes it to `defineModule`. */
  definition: ModuleDefinition;
}
