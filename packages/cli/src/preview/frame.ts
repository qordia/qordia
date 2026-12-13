/**
 * One frame of `qordia theme preview`, in the browser: a module of Qordia's own, from its bundle,
 * on a test desk that runs the runtime compiled to WebAssembly, in a theme's look for one mode.
 */
import dock from '@qordia/dock/dist/index.js';
import inspector from '@qordia/inspector/dist/index.js';
import resolver from '@qordia/intent-resolver/dist/index.js';
import launcher from '@qordia/launcher/dist/index.js';
import type { ModuleContext, ModuleDefinition, ModuleManifest } from '@qordia/module';
import center from '@qordia/notification-center/dist/index.js';
import settings from '@qordia/settings/dist/index.js';
import { type TestDesk, createDesk } from '@qordia/testing';
import type { ResolvedTheme } from '@qordia/theme/engine';

import { MODES, SCENES } from './scenes';

/** Each token's CSS value by its custom property, for each mode by its id. */
export type ModeVariables = Readonly<Record<string, ResolvedTheme['variables']>>;

/** What a scene does once its module has activated, to show it in its state. */
type Play = (desk: TestDesk, context: ModuleContext) => Promise<void>;

const DEFINITIONS: Readonly<Record<string, ModuleDefinition>> = {
  'qordia.dock': dock,
  'qordia.launcher': launcher,
  'qordia.notification-center': center,
  'qordia.intent-resolver': resolver,
  'qordia.settings': settings,
  'qordia.inspector': inspector,
};

const listensFor = { ViewChart: { displayName: 'View Chart', contexts: ['fdc3.instrument'] } };
const app = (appId: string, title: string, intents?: object) => ({
  appId,
  title,
  type: 'web' as const,
  details: { url: `https://apps.example/${appId}/` },
  ...(intents === undefined ? {} : { interop: { intents } }),
});
const DESK = {
  platform: { id: 'preview', name: 'Preview' },
  apps: [
    { ...app('blotter', 'Blotter'), permissions: ['workspaces.manage' as const] },
    app('chart', 'Chart', { listensFor }),
    app('ladder', 'Ladder', { listensFor }),
  ],
};
const instrument = { type: 'fdc3.instrument', name: 'Apple', id: { ticker: 'AAPL' } };

/** A module with settings of its own, one of them locked by machine policy. */
const alerts: ModuleManifest = {
  id: 'acme.alerts',
  version: '1.0.0',
  engine: '*',
  title: 'Alerts',
  main: 'index.js',
  contributes: {
    settings: {
      seconds: { type: 'number', default: 8, title: 'Seconds shown' },
      sound: { type: 'boolean', default: true, title: 'Play a sound' },
    },
  },
};

/** The desk's apps open, the blotter on a user channel. */
const openWindows: Play = async (desk) => {
  const blotter = await desk.connect('blotter');
  await desk.connect('chart');
  await blotter.fdc3.joinUserChannel('fdc3.channel.1');
};

/**
 * Two notifications from the blotter, one with a button, which show for an hour, so that they stay
 * as the user looks.
 */
const notify: Play = async (desk, { settings }) => {
  await settings.set('durationSeconds', 3600);
  const { notifications } = await desk.connect('blotter');
  await notifications.create({ title: 'Price alert', body: 'MSFT crossed 420.00' });
  const actions = [{ title: 'View chart', intent: 'ViewChart' }];
  const filled = { title: 'Order filled', body: '100 AAPL at 189.20', context: instrument };
  await notifications.create({ ...filled, actions });
};

const PLAYS: Readonly<Record<string, Play>> = {
  dock: openWindows,
  'dock-top': async (desk, context) => {
    await context.settings.set('position', 'top');
    await openWindows(desk, context);
  },
  launcher: async (desk, { commands }) => {
    const blotter = await desk.connect('blotter');
    await blotter.workspaces.save('Morning');
    await commands.execute('qordia.launcher.show');
  },
  notifications: notify,
  history: async (desk, context) => {
    await notify(desk, context);
    await context.commands.execute('qordia.notification-center.history');
  },
  resolver: async (desk) => {
    const blotter = await desk.connect('blotter');
    const chart = await desk.connect('chart');
    await chart.fdc3.addIntentListener('ViewChart', () => undefined);
    // It waits for the user's choice, which never comes.
    blotter.fdc3.raiseIntent('ViewChart', instrument).catch(() => undefined);
  },
  settings: () => Promise.resolve(),
  inspector: async (desk, { commands }) => {
    const { fdc3 } = await desk.connect('blotter');
    await fdc3.joinUserChannel('fdc3.channel.1');
    await fdc3.broadcast(instrument);
    await commands.execute('qordia.inspector.show');
  },
};

/**
 * Shows the frame `search` names in the theme's variables `read` gives, or says on the page why it
 * cannot.
 */
export async function preview(search: string, read: () => Promise<ModeVariables>): Promise<void> {
  try {
    await showScene(search, await read());
  } catch (error) {
    const why = error instanceof Error ? error.message : String(error);
    document.body.textContent = `The preview failed: ${why}`;
  }
}

/**
 * Shows the scene and the mode `search` names, such as `?scene=dock&mode=dark`, with the theme's
 * `variables` for that mode. Rejects for a scene or a mode there is none of.
 */
async function showScene(search: string, variables: ModeVariables): Promise<void> {
  const { scene, mode, definition, play } = chosen(search);
  // Module pages set no `--q-*` property of their own, so the root's style stands for the desk's
  // layer. Each value is set as a property's, so none can add a rule to the page.
  const { style } = document.documentElement;
  for (const [name, value] of Object.entries(variables[mode.id] ?? {})) {
    style.setProperty(name, value);
  }
  // A desk's windows take the mode's colour scheme, which the browser's own controls follow, and
  // the system's in high contrast.
  style.colorScheme = mode.id === 'high-contrast' ? '' : mode.id;
  // The gallery's frames take the focus from each other, which on a desk would mean the user went to
  // another window, where flyouts and the dock hide. Here each state stays.
  window.addEventListener(
    'blur',
    (event) => {
      event.stopImmediatePropagation();
    },
    { capture: true },
  );
  let context: ModuleContext | undefined;
  const watched: ModuleDefinition = {
    ...definition,
    activate(ctx) {
      context = ctx;
      return definition.activate(ctx);
    },
  };
  const modules = [{ manifest: scene.manifest, definition: watched }];
  const idle = { manifest: alerts, definition: { activate: () => undefined } };
  // The settings page shows another module's settings, and one locked by machine policy.
  const desk = await createDesk(
    DESK,
    scene.id === 'settings'
      ? { modules: [...modules, idle], locked: ['acme.alerts.sound'] }
      : { modules, dev: scene.id === 'inspector' },
  );
  desk.setSystemLook(mode.look);
  if (context === undefined) {
    throw new Error(`${scene.manifest.id} did not activate`);
  }
  await play(desk, context);
}

/** The scene and the mode `search` names, with what runs the scene. */
function chosen(search: string) {
  const query = new URLSearchParams(search);
  const scene = SCENES.find(({ id }) => id === query.get('scene'));
  const mode = MODES.find(({ id }) => id === query.get('mode'));
  const definition = DEFINITIONS[scene?.manifest.id ?? ''];
  const play = PLAYS[scene?.id ?? ''];
  if (scene === undefined || mode === undefined || definition === undefined || play === undefined) {
    throw new Error(`there is no scene or mode for ${search}`);
  }
  return { scene, mode, definition, play };
}
