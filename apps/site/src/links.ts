/** Where the files of `docs/` and their links go on the site. */

export const HOST = 'https://qordia.app';
export const REPOSITORY = 'https://github.com/qordia/qordia';

/** Files of `docs/` that the site leaves out: the plans of work. */
export const LEFT_OUT = ['BUILD_PLAN.md', 'NATIVE_APPS_PLAN.md'];

/** Pages at the top of the site. Every other file of `docs/` is under `/docs/`. */
const TOP = new Set(['index.md', 'it.md']);

/** The site's file for a file of `docs/`: `adr/README.md` is at `docs/adr/index.md`. */
export function route(file: string): string {
  if (TOP.has(file)) return file;
  const name = file.toLowerCase().replaceAll('_', '-');
  return `docs/${name.replace(/(^|\/)readme\.md$/, '$1index.md')}`;
}

/** The address of a file of the site, such as `/docs/adr/` for `docs/adr/index.md`. */
export function address(file: string): string {
  return `/${file.replace(/(^|\/)index\.(?:md|html)$/, '$1').replace(/\.(?:md|html)$/, '')}`;
}

/** Whether the site serves the file `path` of the repository, a schema. FINOS serves its own. */
export function isServedSchema(path: string): boolean {
  return /^schemas\/(?!ipc\/fdc3\/).+\.json$/.test(path);
}

/**
 * Where a link in a file of `docs/` goes on the site. The docs link to files, so that GitHub can
 * follow them: to each other, to the schemas, which the site serves, and to the rest of the
 * repository, which it does not.
 */
export function resolveLink(href: string, file: string): string {
  if (/^([a-z]+:|#|\/)/i.test(href)) return href;
  const { pathname, hash } = new URL(href, `http://repository/docs/${file}`);
  const path = pathname.slice(1);
  const doc = /^docs\/(.+\.md)$/.exec(path)?.[1];
  if (doc !== undefined && !LEFT_OUT.includes(doc)) return address(route(doc)) + hash;
  return (isServedSchema(path) ? `/${path}` : `${REPOSITORY}/blob/main/${path}`) + hash;
}

/** A heading's anchor as GitHub makes it, since the docs link to those. */
export function slug(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, '')
    .replaceAll(' ', '-');
}
