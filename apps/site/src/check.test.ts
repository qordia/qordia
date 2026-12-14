import { expect, it } from 'vitest';

import { brokenLinks, readPage } from './check';

const docs = readPage('docs/index.html', '<h2 id="start">Start</h2><a class="x" href="/it">IT</a>');

it("reads a page's address, ids and links", () => {
  expect(docs).toEqual({ address: '/docs/', ids: new Set(['start']), links: ['/it'] });
  expect(readPage('index.html', '').address).toBe('/');
  expect(readPage('it.html', '').address).toBe('/it');
});

it('finds links to pages, anchors and files that are not there', () => {
  const links = ['/docs/#start', '#top', '/docs/#end', '/nowhere', '/schemas/a.json', '/b.json'];
  const html = links.map((href) => `<a href="${href}">x</a>`).join('');
  const it = readPage(
    'it.html',
    `<main id="top">${html}</main><a href="https://b.example/x">x</a>`,
  );

  expect(brokenLinks([docs, it], new Set(['/schemas/a.json']))).toEqual([
    '/it links to /docs/#end',
    '/it links to /nowhere',
    '/it links to /b.json',
  ]);
});
