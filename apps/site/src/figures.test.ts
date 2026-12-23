import { readFile } from 'node:fs/promises';

import type { PlatformManifest } from '@qordia/protocol';
import { createDesk } from '@qordia/testing';
import { expect, it } from 'vitest';

import { MANIFEST, REFUSED, saying } from './figures';

const doc = (name: string): Promise<string> =>
  readFile(new URL(`../../../docs/${name}`, import.meta.url), 'utf8');

it.each([
  ['the home page', () => Promise.resolve(MANIFEST.map(({ code }) => code).join('\n'))],
  [
    'docs/CONTRIBUTING.md',
    async () => /```json\n(.+?)```/s.exec(await doc('CONTRIBUTING.md'))?.[1] ?? '',
  ],
])('runs the desk of %s', async (_, text) => {
  const desk = await createDesk(JSON.parse(await text()) as PlatformManifest);
  const { fdc3 } = await desk.connect('customers');
  expect(await fdc3.findInstances({ appId: 'customers' })).toHaveLength(1);
});

it('shows the message of a refused desk as the docs on policy do', async () => {
  expect(await doc('policy.md')).toContain(REFUSED);
});

it('writes out the call that says a context', () => {
  expect(saying({ type: 'fdc3.instrument', name: 'EUR/USD', id: { ticker: 'EURUSD' } })).toBe(
    `await fdc3.broadcast({
  type: 'fdc3.instrument',
  name: 'EUR/USD',
  id: { ticker: 'EURUSD' },
});`,
  );
});
