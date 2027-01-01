import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { HOST, address, route } from './links';
import {
  copyOf,
  descriptionOf,
  firstSentence,
  isPage,
  llmsFull,
  llmsTxt,
  markdownCopy,
  pagesOf,
} from './llms';
import { SIDEBAR } from './nav';

const DOCS = join(import.meta.dirname, '../../../docs');
const SOURCES = readdirSync(DOCS, { recursive: true, encoding: 'utf8' })
  .map((file) => file.replaceAll('\\', '/'))
  .filter(isPage)
  .map((file) => ({ file, text: readFileSync(join(DOCS, file), 'utf8') }));

describe('a Markdown copy of a page', () => {
  it('is beside the page, but for the home page', () => {
    expect(copyOf('start.md')).toBe('docs/start.md');
    expect(copyOf('README.md')).toBe('docs/index.md');
    expect(copyOf('it.md')).toBe('it.md');
    expect(copyOf('index.md')).toBeUndefined();
    expect(isPage('NATIVE_APPS_PLAN.md') || isPage('api/index.html')).toBe(false);
  });

  it('makes each link absolute, and leaves code and links to other sites alone', () => {
    const text = [
      '# FDC3',
      '',
      'See [apps](manifest.md#apps), [IT](it.md), [below](#below) and',
      '[a schema](../schemas/theme.v1.json), [nodejs](https://nodejs.org) or `[x](y.md)`.',
      '',
      '```md',
      '[x](y.md)',
      '```',
    ].join('\n');
    expect(markdownCopy(text, 'fdc3.md')).toBe(
      [
        '# FDC3',
        '',
        `See [apps](${HOST}/docs/manifest#apps), [IT](${HOST}/it), [below](${HOST}/docs/fdc3#below) and`,
        `[a schema](${HOST}/schemas/theme.v1.json), [nodejs](https://nodejs.org) or \`[x](y.md)\`.`,
        '',
        '```md',
        '[x](y.md)',
        '```',
      ].join('\n'),
    );
  });

  it("opens with a page's title and description in place of its front matter", () => {
    const text = '---\nlayout: it\ntitle: For IT\ndescription: What leaves.\n---\n\n## One\n';
    expect(markdownCopy(text, 'it.md')).toBe('# For IT\n\nWhat leaves.\n\n## One\n');
  });

  it('is its page as written, each link to the site made absolute', () => {
    const targets = /\]\([^)\s]*/g;
    for (const { file, text } of SOURCES.filter(
      ({ file }) => !['index.md', 'it.md'].includes(file),
    )) {
      const copy = markdownCopy(text, file);
      expect(copy.replace(targets, ']('), file).toBe(text.replace(targets, ']('));
      for (const [link] of copy.matchAll(targets)) expect(link, file).toMatch(/^\]\([a-z]+:/);
    }
  });
});

describe("a page's first sentence", () => {
  it('ends at its full stop, or at the colon before a list, with links as their text', () => {
    expect(firstSentence('# A\n\nIt runs [apps](x.md). Then more.')).toBe('It runs apps.');
    expect(firstSentence('# A\n\nIt installs in\ntwo ways:\n\n- one')).toBe(
      'It installs in two ways.',
    );
    expect(firstSentence('# A\n\nNo stop')).toBe('No stop');
  });

  it('is none when the title is followed by a list or by nothing', () => {
    expect(firstSentence('# 0001: A\n\n- Status: accepted\n')).toBeUndefined();
    expect(firstSentence('# A\n')).toBeUndefined();
  });
});

describe("a page's description", () => {
  it('is its first sentence, and those after it that fit', () => {
    const long = `${'So '.repeat(50)}on.`;
    expect(descriptionOf('# A\n\nIt runs `x` in [apps](x.md). Then more.')).toBe(
      'It runs x in apps. Then more.',
    );
    expect(descriptionOf('# A\n\nIt is one file: its apps. It has two parts:\n\n- one')).toBe(
      'It is one file: its apps. It has two parts.',
    );
    expect(descriptionOf(`# A\n\nIt runs. ${long} Then more.`)).toBe('It runs.');
    expect(descriptionOf(`# A\n\n${long} Then more.`)).toBe(long);
  });

  it('is the title of a page that opens with a list, as decision records do', () => {
    expect(descriptionOf('# 0001: A `b`\n\n- Status: accepted\n')).toBe(
      'From the docs of Qordia: 0001: A b.',
    );
  });

  it('is of that page alone', () => {
    const pages = [...pagesOf(SOURCES).values()].map(({ copy }) => descriptionOf(copy));
    expect(new Set(pages).size).toBe(pages.length);
  });
});

describe('llms.txt', () => {
  const llms = llmsTxt(pagesOf(SOURCES), 'The summary.');
  const links = [...llms.matchAll(/^- \[[^\]]+\]\(([^)]+)\)/gm)].map(([, link]) => link);

  it('opens with the title, the summary and the base URL, and ends its last line', () => {
    expect(llms).toMatch(/^# Qordia\n\n> The summary\.\n\nBase URL: https:\/\/qordia\.app\/\n\n/);
    expect(llms).toMatch(/[^\n]\n$/);
  });

  it("lists every page's copy once, and the SDK reference", () => {
    const copies = SOURCES.flatMap(({ file }) => copyOf(file) ?? []);
    expect([...links].sort()).toEqual([...copies, 'reference/'].sort());
  });

  it("groups the sidebar's pages as it does, in its order, each with what it is about", () => {
    const headings = [...llms.matchAll(/^## (.+)$/gm)].map(([, title]) => title);
    expect(headings).toEqual([...SIDEBAR.map(({ title }) => title), 'Decision records', 'For IT']);
    const listed = SIDEBAR.flatMap(({ pages }) => pages).filter(({ href }) => !href.includes('#'));
    // The SDK reference is HTML, and has no copy to tell what it is about.
    const expected = listed.map(({ title, href }) =>
      href === '/reference/'
        ? new RegExp(`^${escape(`- [${title}](reference/)`)}$`)
        : new RegExp(`^${escape(`- [${title}](${toCopy(href)}): `)}\\S.*\\.$`),
    );
    const lines = llms.split('\n').filter((line) => /^- \[/.test(line));
    expected.forEach((line, at) => {
      expect(lines[at]).toMatch(line);
    });
  });
});

it('llms-full.txt holds the copies of the pages of the sidebar, each with its address', () => {
  const full = llmsFull(pagesOf(SOURCES));
  const start = SOURCES.find(({ file }) => file === 'start.md');
  expect(full).toContain(
    `${markdownCopy(start?.text ?? '', 'start.md').trimEnd()}\n\nSource: ${HOST}/docs/start\n`,
  );
  expect(full).not.toContain('# 0001:');
  expect(full.match(/^Source: /gm)).toHaveLength(
    SIDEBAR.flatMap(({ pages }) => pages).filter(({ href }) => !/#|^\/reference\//.test(href))
      .length,
  );
});

/** The site's file of the copy of the page at `href`. */
function toCopy(href: string): string {
  const source = SOURCES.find(({ file }) => address(route(file)) === href);
  return copyOf(source?.file ?? '') ?? '';
}

function escape(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}
