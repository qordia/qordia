import { type WindowEvent, app, events, windows } from '@qordia/platform';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { type TestApp, createDesk } from './index';
import { manifest } from './manifest.fixture';

/** A blotter, which controls its own windows only, and a chart, which may open and control any. */
async function apps(): Promise<{ blotter: TestApp; chart: TestApp }> {
  const desk = await createDesk(manifest);
  return { blotter: await desk.connect('blotter'), chart: await desk.connect('chart') };
}

/** Finds a window by its id, as `app` sees it. */
const finder = (app: TestApp) => async (id: string) =>
  (await app.windows.list()).find((window) => window.instanceId === id);

describe('windows', () => {
  it('opens, places, focuses and closes a window, and tells each event', async () => {
    const { chart } = await apps();
    const size = { width: 300, height: 500 };
    const opened = await chart.windows.open('blotter', { position: { x: 700, y: 100 }, size });
    expect(opened).toMatchObject({ appId: 'blotter', position: { x: 700, y: 100 }, size });
    const { instanceId } = opened;
    const heard: WindowEvent[] = [];
    await chart.windows.onEvent(instanceId, (event) => heard.push(event));

    await chart.windows.move(instanceId, { x: 10.4, y: 19.6 });
    await chart.windows.resize(instanceId, { width: 400.2, height: 300 });
    await chart.windows.focus((await chart.windows.current()).instanceId);
    await chart.windows.focus(instanceId);
    await chart.windows.close(instanceId);

    expect(heard.map((event) => event.type)).toEqual([
      'window.moved',
      'window.resized',
      'window.blurred',
      'window.focused',
      'app.closed',
    ]);
    expect(heard.at(-1)?.window).toMatchObject({
      position: { x: 10, y: 20 },
      size: { width: 400, height: 300 },
    });
  });

  it('opens a window at a route of its app, and at none that leaves it', async () => {
    const { blotter, chart } = await apps();

    const opened = await chart.windows.open('blotter', { route: '#/orders' });

    expect(opened.appId).toBe('blotter');
    const away = chart.windows.open('blotter', { route: 'https://evil.example/' });
    await expect(away).rejects.toMatchObject({ name: 'QordiaError', code: 'invalid_input' });
    expect(await blotter.windows.list()).toHaveLength(2);
  });

  it("lists and controls only the app's own windows without windows.manage", async () => {
    const { blotter, chart } = await apps();
    const other = await chart.windows.current();

    const own = await blotter.windows.list();

    expect(own.map((window) => window.appId)).toEqual(['blotter']);
    expect(await chart.windows.list()).toHaveLength(2);
    const denied = { name: 'QordiaError', code: 'permission_denied' };
    await expect(blotter.windows.close(other.instanceId)).rejects.toMatchObject(denied);
    await expect(blotter.windows.open('chart')).rejects.toMatchObject(denied);
  });
});

describe('a native app', () => {
  it('is listed with why it cannot start on a test desk, which starts no programs', async () => {
    const details = { path: 'C:\\Tools\\risk.exe' };
    const risk = { appId: 'risk', title: 'Risk', type: 'native' as const, details };
    const desk = await createDesk({ ...manifest, apps: [...manifest.apps, risk] });
    const { windows } = await desk.connect('chart');

    const listed = await windows.apps();
    const { native, unavailable } = listed.find(({ appId }) => appId === 'risk') ?? {};
    expect(native).toBe(true);
    const refused = { name: 'QordiaError', code: 'unavailable', message: unavailable };
    await expect(windows.open('risk')).rejects.toMatchObject(refused);
    expect(listed.find(({ appId }) => appId === 'chart')).not.toHaveProperty('native');
  });
});

describe('the state of a window', () => {
  it('minimises, maximises and restores a window, which says so', async () => {
    const { chart } = await apps();
    const size = { width: 300, height: 500 };
    const opened = await chart.windows.open('blotter', { size });
    expect(opened).toMatchObject({ state: 'normal' });
    const { instanceId } = opened;
    const heard: string[] = [];
    await chart.events.on('window.stateChanged', ({ window }) => heard.push(window.state));

    await chart.windows.maximize(instanceId);
    await chart.windows.minimize(instanceId);
    await chart.windows.restore(instanceId);
    await chart.windows.restore(instanceId);

    expect(heard).toEqual(['maximized', 'minimized', 'maximized', 'normal']);
    const windows = await chart.windows.list();
    expect(windows.find((window) => window.instanceId === instanceId)).toMatchObject({ size });
  });

  it('hides a window and shows it again, which says so', async () => {
    const { chart } = await apps();
    const { instanceId } = await chart.windows.open('blotter');
    const heard: boolean[] = [];
    await chart.events.on('window.stateChanged', ({ window }) => heard.push(window.shown));

    await chart.windows.hide(instanceId);
    await chart.windows.show(instanceId);
    await chart.windows.hide(instanceId);
    await chart.windows.focus(instanceId);

    expect(heard).toEqual([false, true, false, true]);
  });
});

describe('windows that belong together', () => {
  it('snap, move as one and part, as an app has them', async () => {
    const { blotter, chart } = await apps();
    const me = await chart.windows.current();
    const [a, b] = [me.instanceId, (await blotter.windows.current()).instanceId];
    const size = { width: 400, height: 300 };
    for (const id of [a, b]) await chart.windows.resize(id, size);
    await chart.windows.move(a, { x: 100, y: 100 });
    const at = finder(chart);

    await chart.windows.snap(b, a, 'right');
    expect(await at(b)).toMatchObject({ position: { x: 500, y: 100 }, snapped: [a] });
    await chart.windows.move(b, { x: 700, y: 200 }, { group: true });
    expect(await at(a)).toMatchObject({ position: { x: 300, y: 200 }, snapped: [b] });

    const opened = await chart.windows.open('blotter', {
      size,
      snapTo: { instanceId: a, side: 'bottom' },
    });
    const below = await at(opened.instanceId);
    expect(below?.position.x).toBe(300);
    expect(new Set(below?.snapped)).toEqual(new Set([a, b]));

    await chart.windows.unsnap(b);
    expect((await at(b))?.snapped).toEqual([]);
    const denied = { name: 'QordiaError', code: 'permission_denied' };
    await expect(blotter.windows.snap(b, a, 'left')).rejects.toMatchObject(denied);
  });

  it('makes windows share a frame, and takes them out again', async () => {
    const { chart, blotter } = await apps();
    const a = (await chart.windows.current()).instanceId;
    const b = (await blotter.windows.current()).instanceId;
    const at = finder(chart);
    await chart.windows.move(a, { x: 100, y: 100 });

    await chart.windows.tab(b, a, 0);
    expect(await at(b)).toMatchObject({ position: { x: 100, y: 100 }, tabs: [b, a], shown: true });
    expect(await at(a)).toMatchObject({ tabs: [b, a], shown: false });
    await chart.windows.focus(a);
    expect(await at(b)).toMatchObject({ shown: false });

    const opened = await chart.windows.open('blotter', { tabWith: a });
    expect(opened).toMatchObject({ tabs: [b, a, opened.instanceId] });
    await chart.windows.untab(a, { x: 7, y: 8 });
    expect(await at(a)).toMatchObject({ position: { x: 7, y: 8 }, tabs: [], shown: true });
  });
});

describe('events', () => {
  it('calls the handlers of one type until they unsubscribe, even after one fails', async () => {
    const report = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const { chart } = await apps();
    const opened: string[] = [];
    await chart.events.on('app.launched', () => {
      throw new Error('a bug in the app');
    });
    const listener = await chart.events.on('app.launched', (event) => {
      opened.push(event.window.appId);
    });

    await chart.windows.open('blotter');
    await listener.unsubscribe();
    await chart.windows.open('blotter');

    expect(opened).toEqual(['blotter']);
    expect(report).toHaveBeenCalledTimes(2);
    report.mockRestore();
  });
});

describe('install', () => {
  afterEach(() => {
    Reflect.deleteProperty(globalThis, '__QORDIA__');
    Reflect.deleteProperty(globalThis, 'fdc3');
  });

  it("makes the page's own platform and window.fdc3 the app's", async () => {
    const unavailable = { name: 'QordiaError', code: 'unavailable' };
    await expect(windows.current()).rejects.toMatchObject(unavailable);
    await expect(events.on('app.closed', vi.fn())).rejects.toMatchObject(unavailable);
    const { chart } = await apps();

    await chart.install();

    expect(await app.getManifest()).toMatchObject({ appId: 'chart', title: 'Chart' });
    expect(await windows.current()).toEqual(await chart.windows.current());
    expect(globalThis).toHaveProperty('fdc3', chart.fdc3);
  });

  it('moves the page to another desk, with its events', async () => {
    const { chart: before } = await apps();
    await before.install();
    await events.on('app.launched', vi.fn());
    const { chart } = await apps();
    await chart.install();
    const launched = vi.fn();
    await events.on('app.launched', launched);

    await chart.windows.open('blotter');

    expect(launched).toHaveBeenCalledTimes(1);
  });
});
