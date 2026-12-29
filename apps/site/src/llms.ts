/**
 * The docs as AI tools read them, after llms.txt 2.1 (https://llmstxt.org/): a Markdown copy of
 * each page beside it, `/llms.txt`, which lists them, and `/llms-full.txt`, the sidebar's pages in
 * one file. The site writes them, and `qordia mcp` serves the copies of its own version.
 */
import { HOST, LEFT_OUT, address, resolveLink, route } from './links';
import { SIDEBAR } from './nav';
import { linkText, plain } from './sections';

/** A file of `docs/`, such as `adr/README.md`, and its text. */
export interface Source {
  readonly file: string;
  readonly text: string;
}

/** Whether the file `file` of `docs/` is a page of the site. The SDK reference in `api/` is HTML. */
export function isPage(file: string): boolean {
  return file.endsWith('.md') && !LEFT_OUT.includes(file) && !file.startsWith('api/');
}

/**
 * The site's file of the Markdown copy of the file `file` of `docs/`, such as `docs/start.md`, if it
 * is a page of the docs. The home page is the site's own.
 */
export function copyOf(file: string): string | undefined {
  return isPage(file) && file !== 'index.md' ? route(file) : undefined;
}

/** Front matter, which only pages with a layout of their own have. */
const FRONT_MATTER = /^---\n([\s\S]*?)\n---\n/;
/**
 * What the copy changes: code, fenced or inline, which it leaves alone, and the target of an inline
 * link.
 */
const MARKDOWN =
  /^[ \t]*(`{3,}|~{3,})[^\n]*\n[\s\S]*?\n[ \t]*\1[ \t]*$|(`+)[\s\S]*?\2|\]\(([^()\s]+)/gm;

/** A link with a scheme of its own, which the copy keeps as it is written. */
const ELSEWHERE = /^[a-z][a-z\d+.-]*:/i;

/**
 * The Markdown copy of the page `file`, whose text is `text`: the text, with every link that is
 * not to another site made absolute, to where the site has it. Front matter becomes the page's
 * title, as a heading, and its description.
 */
export function markdownCopy(text: string, file: string): string {
  const page = HOST + address(route(file));
  const body = text.replace(/\r\n/g, '\n').replace(FRONT_MATTER, (_, yaml: string) => {
    const field = (name: string) => new RegExp(`^${name}: (.+)$`, 'm').exec(yaml)?.[1];
    const title = field('title');
    return title === undefined ? '' : `# ${title}\n\n${field('description') ?? ''}\n`;
  });
  return body.replace(MARKDOWN, (match, _fence, _code, href: string | undefined) => {
    if (href === undefined) return match;
    const to = resolveLink(href, file);
    return `](${ELSEWHERE.test(to) ? to : new URL(to, page).href}`;
  });
}

/** A page's title: its first heading. */
function titleOf(copy: string): string {
  return /^# (.+)$/m.exec(copy)?.[1] ?? '';
}

/**
 * The paragraph after a page's title, with its links as their text. None if the title is followed by
 * a list, a table, a quote or code, as decision records are.
 */
function opening(copy: string): string | undefined {
  const after = copy.slice(copy.search(/^# /m)).split('\n').slice(1).join('\n').trimStart();
  const paragraph = after.split(/\n\s*\n/)[0] ?? '';
  if (paragraph === '' || /^([-*+] |[>|#]|`{3}|~{3}|\d+\. )/.test(paragraph)) return undefined;
  return linkText(paragraph).replace(/\s+/g, ' ').trim();
}

/** The first sentence of a page, if it opens with one. One that leads into a list ends at its colon. */
export function firstSentence(copy: string): string | undefined {
  const text = opening(copy);
  if (text === undefined) return undefined;
  const end = /[.:](?=\s|$)/.exec(text);
  return end === null ? text : `${text.slice(0, end.index)}.`;
}

/** About as much of a page's description as a search engine shows. */
const DESCRIPTION = 160;

/**
 * What a search engine shows under a page's title: the page's first sentence, and those after it
 * that fit. A page that opens with none, as decision records do, is described by its title.
 */
export function descriptionOf(copy: string): string {
  const text = opening(copy);
  if (text === undefined) return `From the docs of Qordia: ${plain(titleOf(copy))}.`;
  const [first = '', ...rest] = plain(text)
    .replace(/:$/, '.')
    .split(/(?<=\.)\s/);
  let description = first;
  for (const sentence of rest) {
    if (description.length + 1 + sentence.length > DESCRIPTION) break;
    description += ` ${sentence}`;
  }
  return description;
}

/** A page: its Markdown copy, and the site's file of it. */
export interface Page {
  copy: string;
  at: string;
}

/** The pages of `sources`, by their addresses, such as `/docs/start`. */
export function pagesOf(sources: readonly Source[]): Map<string, Page> {
  const pages = new Map<string, Page>();
  for (const { file, text } of sources) {
    const at = copyOf(file);
    if (at !== undefined) {
      pages.set(address(route(file)), { copy: markdownCopy(text, file), at });
    }
  }
  return pages;
}

/** A line of llms.txt: a link to the copy `at`, titled `title`, and what the page is about. */
function line(title: string, at: string, copy: string): string {
  const about = firstSentence(copy);
  return `- [${title}](${at})${about === undefined ? '' : `: ${about}`}`;
}

/**
 * The sidebar's pages, by group, each with its title and copy. A link into a section of a page is
 * left out, since the page is there. A link to what is no page of the docs, the SDK reference,
 * has no copy.
 */
function sidebarPages(pages: ReadonlyMap<string, Page>) {
  return SIDEBAR.map(({ title, pages: links }) => ({
    title,
    pages: links
      .filter(({ href }) => !href.includes('#'))
      .map((link) => ({ ...link, page: pages.get(link.href) })),
  }));
}

/** `/llms.txt`: what the site is, `summary`, and a line for each of `pages`. */
export function llmsTxt(pages: ReadonlyMap<string, Page>, summary: string): string {
  const groups = sidebarPages(pages).map(({ title, pages: links }) => [
    `## ${title}`,
    ...links.map(({ title: name, href, page }) =>
      page === undefined ? `- [${name}](${href.slice(1)})` : line(name, page.at, page.copy),
    ),
  ]);
  const records = [...pages.values()]
    .filter(({ at }) => /^docs\/adr\/\d{4}-/.test(at))
    .sort((a, b) => a.at.localeCompare(b.at))
    .map(({ copy, at }) => `- [${titleOf(copy)}](${at})`);
  const it = pages.get('/it');
  const parts = [
    '# Qordia',
    `> ${summary}`,
    `Base URL: ${HOST}/`,
    "Each link is to a page's Markdown copy, which is at the page's own address with `.md` at its " +
      'end. The SDK reference is HTML, at `reference/`, and the JSON Schemas are at `schemas/`.',
    ...groups.map((group) => group.join('\n')),
    ['## Decision records', ...records].join('\n'),
    ...(it === undefined ? [] : [`## For IT\n${line(titleOf(it.copy), it.at, it.copy)}`]),
  ];
  return `${parts.join('\n\n')}\n`;
}

/** `/llms-full.txt`: the copies of the sidebar's pages, in its order, each with its address. */
export function llmsFull(pages: ReadonlyMap<string, Page>): string {
  const copies = sidebarPages(pages).flatMap(({ pages }) =>
    pages.flatMap(({ href, page }) =>
      page === undefined ? [] : [`${page.copy.trimEnd()}\n\nSource: ${HOST}${href}`],
    ),
  );
  return `${copies.join('\n\n')}\n`;
}
