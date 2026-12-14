import { cpSync, existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import type { SiteConfig } from 'vitepress';

import { brokenLinks, readPage } from '../src/check';
import { HOST, isServedSchema } from '../src/links';

const ROOT = join(import.meta.dirname, '../../..');
const REFERENCE = join(ROOT, 'docs/api');

/** Every file under `folder`, as a path in it with `/` between its parts. */
const filesOf = (folder: string): string[] =>
  readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name).slice(folder.length + 1))
    .map((file) => file.replaceAll('\\', '/'));

/** Copies the schemas to the addresses their `$id`s name. */
function publishSchemas(outDir: string): void {
  for (const path of filesOf(join(ROOT, 'schemas')).map((file) => `schemas/${file}`)) {
    if (!isServedSchema(path)) continue;
    const { $id } = JSON.parse(readFileSync(join(ROOT, path), 'utf8')) as { $id?: string };
    if ($id !== `${HOST}/${path}`) {
      throw new Error(`${path} has the $id ${String($id)}, which is not its address`);
    }
    cpSync(join(ROOT, path), join(outDir, path));
  }
}

/** Adds what is not a page of `docs/`, then checks every link of the site's pages. */
export function publish({ outDir }: SiteConfig): void {
  if (!existsSync(join(REFERENCE, 'index.html'))) {
    throw new Error('the site links to the SDK reference: run `pnpm reference` first');
  }
  cpSync(REFERENCE, join(outDir, 'reference'), { recursive: true });
  publishSchemas(outDir);

  const files = filesOf(outDir);
  const pages = files
    .filter((file) => file.endsWith('.html') && !file.startsWith('reference/'))
    .map((file) => readPage(file, readFileSync(join(outDir, file), 'utf8')));
  const served = new Set(['/reference/', ...files.map((file) => `/${file}`)]);
  const broken = brokenLinks(pages, served);
  if (broken.length > 0) throw new Error(`broken links:\n${broken.join('\n')}`);
}
