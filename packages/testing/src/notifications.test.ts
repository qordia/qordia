import { type ModuleManifest, type ShownNotification, defineModule } from '@qordia/module';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { createDesk } from './index';
import { instrument, manifest } from './manifest.fixture';

const center: ModuleManifest = {
  id: 'acme.center',
  version: '1.0.0',
  engine: '*',
  title: 'Notifications',
  main: 'index.js',
  permissions: ['notifications.manage'],
  contributes: {
    notificationActions: [
      {
        id: 'acme.center.chart',
        title: 'Chart it',
        intent: 'ViewChart',
        contexts: ['fdc3.instrument'],
      },
    ],
  },
};

afterEach(() => {
  vi.useRealTimers();
  Reflect.deleteProperty(globalThis, 'fdc3');
});

/** A desk with a notification center, and what that shows. */
async function deskWithCenter() {
  const shown: ShownNotification[] = [];
  const definition = defineModule({
    async activate(ctx) {
      await ctx.notifications.onCreated((notification) => shown.push(notification));
    },
  });
  const desk = await createDesk(manifest, { modules: [{ manifest: center, definition }] });
  return { desk, shown };
}

it('a button of a notification comes back to the window that made it', async () => {
  const { desk, shown } = await deskWithCenter();
  const [blotter, other] = [await desk.connect('blotter'), await desk.connect('blotter')];
  const [heard, heardToo] = [vi.fn(), vi.fn()];
  // The manifest does not have to name an intent that only the app's own notifications raise.
  await blotter.fdc3.addIntentListener('AcknowledgeOrder', heard);
  await other.fdc3.addIntentListener('AcknowledgeOrder', heardToo);
  const { appId, instanceId } = await blotter.windows.current();
  const app = { appId, instanceId };
  const context = { type: 'acme.order', id: { order: '5' } };
  const actions = [{ title: 'Got it', intent: 'AcknowledgeOrder', app }];
  await blotter.notifications.create({ title: 'Filled', context, actions });
  const [button] = await vi.waitFor(() => {
    expect(shown[0]?.actions).toEqual(actions);
    return shown[0]?.actions ?? [];
  });

  // As the center does once the user presses the button.
  const chart = await desk.connect('chart');
  await chart.fdc3.raiseIntent(button?.intent ?? '', context, button?.app);
  await vi.waitFor(() => {
    expect(heard).toHaveBeenCalledWith(context, expect.anything());
  });
  expect(heardToo).not.toHaveBeenCalled();
});

describe('notifications', () => {
  it('go to the notification center with their buttons and metadata', async () => {
    const { desk, shown } = await deskWithCenter();
    const blotter = await desk.connect('blotter');
    const metadata = { traceId: 't-1' };
    const ticket = { title: 'Ticket', intent: 'StartTrade' };
    const context = instrument('AAPL');
    const request = { title: 'Filled', context, actions: [ticket], metadata };
    const id = await blotter.notifications.create(request);

    await vi.waitFor(() => {
      expect(shown).toHaveLength(1);
    });
    const chart = { title: 'Chart it', intent: 'ViewChart' };
    const app = { appId: 'blotter', title: 'Blotter' };
    expect(shown[0]).toEqual({ id, app, ...request, actions: [ticket, chart] });
    expect(desk.systemNotifications).toEqual([]);
  });

  it('go to the operating system, without buttons, on a desk without a center', async () => {
    const desk = await createDesk(manifest);
    const blotter = await desk.connect('blotter');
    const actions = [{ title: 'Ticket', intent: 'StartTrade' }];
    await blotter.notifications.create({ title: 'Filled', body: '100 AAPL', actions });

    expect(desk.systemNotifications).toEqual([{ title: 'Blotter: Filled', body: '100 AAPL' }]);
  });

  it('go to the operating system once they have waited ten seconds for the center', async () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    const definition = defineModule({ activate: () => Promise.resolve() });
    const desk = await createDesk(manifest, { modules: [{ manifest: center, definition }] });
    const blotter = await desk.connect('blotter');
    await blotter.notifications.create({ title: 'Filled' });
    expect(desk.systemNotifications).toEqual([]);

    vi.setSystemTime(Date.now() + 10_000);
    expect(desk.systemNotifications).toEqual([{ title: 'Blotter: Filled', body: '' }]);
  });

  it('need a title', async () => {
    const desk = await createDesk(manifest);
    const blotter = await desk.connect('blotter');
    const untitled = blotter.notifications.create({ title: '' });
    await expect(untitled).rejects.toMatchObject({ code: 'invalid_input' });
  });
});
