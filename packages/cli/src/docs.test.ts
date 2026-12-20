import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from './desk.fixture';
import { loadDocs, readSchema, schemaNames } from './docs';

const folder = newFolders('docs');

/** Docs of three pages, and the home page, which is the site's and not the docs'. */
function threePages() {
  const root = folder();
  writeFiles(root, {
    'index.md': '---\nlayout: home\n---\n',
    'README.md': '# What Qordia is\n\nIt links apps. See [the manifest](manifest.md#apps).\n',
    'manifest.md':
      '# The desk manifest\n\n## Apps\n\nEach app has an `appId`.\n\n## Apps\n\nAgain.\n',
    'adr/README.md': '# Decision records\n\nOne file for each decision.\n',
    'BUILD_PLAN.md': '# The plan\n',
  });
  return loadDocs(root);
}

describe('the docs qordia mcp serves', () => {
  it('reads a page by its address, its copy, or its site', () => {
    const docs = threePages();
    const page =
      '# What Qordia is\n\nIt links apps. See [the manifest](https://qordia.app/docs/manifest#apps).\n';
    for (const url of [
      '/docs/',
      '/docs/index.md',
      'https://qordia.app/docs/#top',
      'docs/index.md',
    ]) {
      expect(docs.read(url), url).toBe(page);
    }
    expect(docs.read('/docs/adr/index.md')).toMatch(/^# Decision records/);
  });

  it('refuses what is not a page of the docs', () => {
    const docs = threePages();
    for (const url of ['/docs/build-plan', '/', '/docs/nothing', 'https://example.com/docs/']) {
      expect(() => docs.read(url), url).toThrow(
        /not (a page of the docs|on https:\/\/qordia\.app)/,
      );
    }
  });

  it('finds sections as the site does, with their addresses', () => {
    const [hit, again] = threePages().search('appId');
    expect(hit).toEqual({
      title: 'Apps',
      page: 'The desk manifest',
      url: 'https://qordia.app/docs/manifest#apps',
      text: 'Each app has an `appId`.',
    });
    expect(again).toBeUndefined();
    expect(threePages().search('again')[0]?.url).toBe('https://qordia.app/docs/manifest#apps-1');
  });

  it('reads the docs it ships', () => {
    expect(loadDocs().read('/docs/ai-coding-tools')).toMatch(/^# Build with an AI coding tool/);
  });
});

describe('the schemas qordia mcp serves', () => {
  it('are those of the files a desk has, by their names', () => {
    expect(schemaNames()).toEqual(
      expect.arrayContaining(['module-manifest.v1', 'platform-manifest.v1', 'policy.v1']),
    );
    const root = folder();
    writeFiles(root, { 'a.v1.json': '{}', 'README.md': '' });
    expect(schemaNames(root)).toEqual(['a.v1']);
    expect(readSchema('a.v1', root)).toBe('{}');
    expect(() => readSchema('../a.v1', root)).toThrow('there is no schema ../a.v1');
  });
});
