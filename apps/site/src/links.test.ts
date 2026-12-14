import { expect, it } from 'vitest';

import { resolveLink, route, slug } from './links';

it('puts docs/ under /docs/, but for the pages at the top', () => {
  expect(route('index.md')).toBe('index.md');
  expect(route('it.md')).toBe('it.md');
  expect(route('fdc3.md')).toBe('docs/fdc3.md');
  expect(route('README.md')).toBe('docs/index.md');
  expect(route('adr/README.md')).toBe('docs/adr/index.md');
  expect(route('ENGINEERING_STANDARDS.md')).toBe('docs/engineering-standards.md');
});

it('follows a link from one doc to another', () => {
  expect(resolveLink('manifest.md#sign-in', 'fdc3.md')).toBe('/docs/manifest#sign-in');
  expect(resolveLink('../manifest.md', 'security/auth.md')).toBe('/docs/manifest');
  expect(resolveLink('adr/README.md', 'README.md')).toBe('/docs/adr/');
  expect(resolveLink('it.md#secrets', 'README.md')).toBe('/it#secrets');
});

it('sends a link out of docs/ to the schemas on the site, or to GitHub', () => {
  expect(resolveLink('BUILD_PLAN.md', 'CONTRIBUTING.md')).toBe(
    'https://github.com/qordia/qordia/blob/main/docs/BUILD_PLAN.md',
  );
  expect(resolveLink('../schemas/theme.v1.json', 'theming.md')).toBe('/schemas/theme.v1.json');
  expect(resolveLink('../../schemas/theme.v1.json', 'adr/0014-x.md')).toBe(
    '/schemas/theme.v1.json',
  );
  expect(resolveLink('../examples/storage-python', 'storage-server.md')).toBe(
    'https://github.com/qordia/qordia/blob/main/examples/storage-python',
  );
});

it('leaves every other link alone', () => {
  for (const href of ['https://fdc3.finos.org/', 'mailto:a@b.example', '#slots', '/it']) {
    expect(resolveLink(href, 'fdc3.md')).toBe(href);
  }
});

it("makes GitHub's anchors", () => {
  expect(slug("The desk's look")).toBe('the-desks-look');
  expect(slug('window.fdc3 in every app window')).toBe('windowfdc3-in-every-app-window');
  expect(slug('Coming from FDC3 2.x')).toBe('coming-from-fdc3-2x');
  expect(slug('Commands and dock items')).toBe('commands-and-dock-items');
});
