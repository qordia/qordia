import { expect, it } from 'vitest';

import { plain, sectionsOf } from './sections';

it('splits a page at its headings, each with its anchor and the headings above it', () => {
  const copy = [
    '# The manifest',
    'Intro.',
    '## `apps`',
    'Each app.',
    '```md',
    '# not a heading',
    '```',
    '### Window [size](https://x.example)',
    'Pixels.',
    '## Apps',
    'Again.',
  ].join('\n');
  expect(sectionsOf(copy, '/docs/manifest')).toEqual([
    { id: '/docs/manifest', title: 'The manifest', titles: [], text: 'Intro.' },
    {
      id: '/docs/manifest#apps',
      title: 'apps',
      titles: ['The manifest'],
      text: 'Each app.\n```md\n# not a heading\n```',
    },
    {
      id: '/docs/manifest#window-size',
      title: 'Window size',
      titles: ['The manifest', 'apps'],
      text: 'Pixels.',
    },
    { id: '/docs/manifest#apps-1', title: 'Apps', titles: ['The manifest'], text: 'Again.' },
  ]);
});

it('reads Markdown as the page shows it', () => {
  expect(plain('Run `qordia validate`, see [the CLI](https://qordia.app/docs/cli).')).toBe(
    'Run qordia validate, see the CLI.',
  );
});
