import type { ThemeState } from '@qordia/platform';
import { expect, it } from 'vitest';

import { createDesk } from './index';
import { manifest } from './manifest.fixture';

it("follows the system's look and the user's mode, and tells every page", async () => {
  const desk = await createDesk(manifest);
  const blotter = await desk.connect('blotter');
  const chart = await desk.connect('chart');
  const heard: ThemeState[] = [];
  const listener = await blotter.theme.onChange((theme) => heard.push(theme));
  const light = await chart.theme.get();

  desk.setSystemLook({ dark: true });
  await chart.theme.setMode('light');
  desk.setSystemLook({ dark: true, highContrast: true, reducedMotion: true });
  await listener.unsubscribe();
  await chart.theme.setMode('system');

  expect(light).toMatchObject({
    mode: 'light',
    choice: 'system',
    locked: false,
    reducedMotion: false,
    theme: { id: 'qordia.default', productName: 'Qordia' },
  });
  expect(heard.map(({ mode, choice }) => [mode, choice])).toEqual([
    ['dark', 'system'],
    ['light', 'light'],
    ['high-contrast', 'light'],
  ]);
  const surface = heard.map(({ variables }) => variables['--q-color-surface']);
  expect(surface[0]).not.toBe(light.variables['--q-color-surface']);
  expect(surface[1]).toBe(light.variables['--q-color-surface']);
  expect(heard.at(-1)?.reducedMotion).toBe(true);
  await expect(chart.theme.get()).resolves.toMatchObject({ mode: 'high-contrast' });
});
