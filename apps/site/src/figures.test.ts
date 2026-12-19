import { readFile } from 'node:fs/promises';

import type { PlatformManifest } from '@qordia/protocol';
import { createDesk } from '@qordia/testing';
import { expect, it } from 'vitest';

import { MANIFEST, REFUSED } from './figures';

const doc = (name: string): Promise<string> =>
  readFile(new URL(`../../../docs/${name}`, import.meta.url), 'utf8');

it.each([
  ['Fig. 1', () => Promise.resolve(MANIFEST.map(({ code }) => code).join('\n'))],
  [
    'docs/CONTRIBUTING.md',
    async () => /```json\n(.+?)```/s.exec(await doc('CONTRIBUTING.md'))?.[1] ?? '',
  ],
])('runs the desk of %s', async (_, text) => {
  const desk = await createDesk(JSON.parse(await text()) as PlatformManifest);
  const { fdc3 } = await desk.connect('customers');
  expect(await fdc3.findInstances({ appId: 'customers' })).toHaveLength(1);
});

it('shows the message in Fig. 4 as the docs on policy do', async () => {
  expect(await doc('policy.md')).toContain(REFUSED);
});
