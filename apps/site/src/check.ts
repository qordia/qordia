/** Checks of the built site that VitePress does not make. */
import { HOST, address } from './links';

/** A built page: its address, the ids a link may point at, and where its links go. */
interface Page {
  address: string;
  ids: Set<string>;
  links: string[];
}

const all = (html: string, pattern: RegExp): string[] =>
  [...html.matchAll(pattern)].flatMap(([, value]) => value ?? []);

/** Reads `html`, the file `name` of the site, such as `docs/adr/index.html`. */
export function readPage(name: string, html: string): Page {
  return {
    address: address(name),
    ids: new Set(all(html, /\sid="([^"]+)"/g)),
    links: all(html, /<a\b[^>]*?\shref="([^"]+)"/g),
  };
}

/** The links to this site that lead nowhere, given its pages and its other files' addresses. */
export function brokenLinks(pages: Page[], files: Set<string>): string[] {
  const byAddress = new Map(pages.map((page) => [page.address, page]));
  return pages.flatMap((page) =>
    page.links.flatMap((link) => {
      const { origin, pathname, hash } = new URL(link, HOST + page.address);
      if (origin !== HOST || files.has(pathname)) return [];
      const target = byAddress.get(pathname);
      const id = decodeURIComponent(hash.slice(1));
      const found = target !== undefined && (id === '' || target.ids.has(id));
      return found ? [] : [`${page.address} links to ${link}`];
    }),
  );
}
