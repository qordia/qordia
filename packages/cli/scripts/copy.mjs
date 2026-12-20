// Copies into the CLI's package what it reads as it runs, from the repository: the templates that
// `qordia create` and `qordia add` write from, leaving out what building or installing them leaves
// behind, and the docs' pages and the schemas that `qordia mcp` serves.
import { cpSync, readdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';

const BUILT = /[\\/](?:node_modules|target|bin|obj|dist)$/;
/** What the site leaves out of the docs: the SDK reference, which is HTML, and the plan of work. */
const NOT_PAGES = /[\\/]docs[\\/](?:api|BUILD_PLAN\.md)$/;

for (const folder of ['templates', 'docs', 'schemas'])
  rmSync(folder, { recursive: true, force: true });
cpSync('../../templates', 'templates', { recursive: true, filter: (path) => !BUILT.test(path) });
cpSync('../../docs', 'docs', { recursive: true, filter: (path) => !NOT_PAGES.test(path) });
// The schemas of the files a desk's author writes, which are at the top: not the IPC messages.
for (const file of readdirSync('../../schemas').filter((name) => name.endsWith('.json'))) {
  cpSync(join('../../schemas', file), join('schemas', file));
}
