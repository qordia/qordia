/**
 * The docs' sections, and how they are searched. The site's search box and `qordia mcp` search them
 * the same way: the site in the index VitePress builds from its pages, and the CLI in one it builds
 * from the Markdown copies.
 */
import type MiniSearch from 'minisearch';

import { slug } from './links';

/** The fields a section is found by, and how. */
export const SEARCH = {
  fields: ['title', 'titles', 'text'],
  options: { fuzzy: 0.2, prefix: true, boost: { title: 4, text: 2 } },
  hits: 8,
} as const;

/** A section of a page: its address, its heading, and the headings it is under. */
export interface Section {
  id: string;
  title: string;
  titles: string[];
  text: string;
}

/** A section a search found: its id, its title, the page and sections it is in, and its text. */
export interface Found {
  id: string;
  title: string;
  page: string;
  /** Empty if the index does not keep it, as the site's does not. */
  text: string;
}

/** The sections of `index` that fit `query` best, as the site's search finds them. */
export function bestFit<T>(index: MiniSearch<T>, query: string): Found[] {
  return index
    .search(query, SEARCH.options)
    .slice(0, SEARCH.hits)
    .map(({ id, title, titles, text }) => ({
      id: id as string,
      title: title as string,
      page: (titles as string[]).join(', '),
      text: (text as string | undefined) ?? '',
    }));
}

const FENCE = /^\s*(`{3,}|~{3,})/;
const HEADING = /^(#{1,6})\s+(.+?)\s*#*\s*$/;

/** `markdown` with each inline link as its text. */
export function linkText(markdown: string): string {
  return markdown.replace(/\[([^\]]*)\]\([^)]*\)/g, '$1');
}

/**
 * Markdown as a person reads it, and as the site's index has a page's text: a link as its text, and
 * code without its backticks.
 */
export function plain(markdown: string): string {
  return linkText(markdown).replaceAll('`', '');
}

/** A line of Markdown, with its heading's level and title if it is a heading outside code. */
interface Line {
  text: string;
  heading?: { level: number; title: string };
}

/** The lines of `markdown`, each heading outside code told. */
function linesOf(markdown: string): Line[] {
  let fence: string | undefined;
  return markdown.split('\n').map((text) => {
    const marks = FENCE.exec(text)?.[1];
    if (marks === undefined) {
      const [, hashes, title] = (fence === undefined ? HEADING.exec(text) : null) ?? [];
      if (hashes === undefined || title === undefined) return { text };
      return { text, heading: { level: hashes.length, title } };
    }
    if (fence === undefined) fence = marks;
    else if (marks.startsWith(fence)) fence = undefined;
    return { text };
  });
}

/** Gives each heading of a page GitHub's anchor, with `-1`, `-2` and so on after one used before. */
function anchors(): (title: string) => string {
  const used = new Map<string, number>();
  return (title) => {
    const anchor = slug(title);
    const times = used.get(anchor) ?? 0;
    used.set(anchor, times + 1);
    return times === 0 ? anchor : `${anchor}-${String(times)}`;
  };
}

/**
 * The sections of the Markdown `copy` of the page at `address`, one for each heading, as the site
 * makes them, each with a different id.
 */
export function sectionsOf(copy: string, address: string): Section[] {
  const sections: Section[] = [];
  const above: { level: number; title: string }[] = [];
  const anchor = anchors();
  for (const { text, heading } of linesOf(copy)) {
    if (heading === undefined) {
      const last = sections.at(-1);
      if (last !== undefined) last.text += `${text}\n`;
      continue;
    }
    const title = plain(heading.title);
    while ((above.at(-1)?.level ?? 0) >= heading.level) above.pop();
    // The page's own title is the page.
    const id =
      sections.length === 0 && heading.level === 1 ? address : `${address}#${anchor(title)}`;
    sections.push({ id, title, titles: above.map((at) => at.title), text: '' });
    above.push({ level: heading.level, title });
  }
  return sections.map((section) => ({ ...section, text: section.text.trim() }));
}
