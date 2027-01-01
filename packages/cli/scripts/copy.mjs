// Copies into the CLI's package what it reads as it runs, from the repository: the templates that
// `qordia create` and `qordia add` write from, leaving out what building or installing them leaves
// behind, and the docs' pages and the schemas that `qordia mcp` serves.
import { cpSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const BUILT = /[\\/](?:node_modules|target|bin|obj|dist)$/;
/** What the site leaves out of the docs: the SDK reference, which is HTML, and the plans of work. */
const NOT_PAGES = /[\\/]docs[\\/](?:api|(?:BUILD|NATIVE_APPS)_PLAN\.md)$/;

for (const folder of ['templates', 'docs', 'schemas'])
  rmSync(folder, { recursive: true, force: true });
cpSync('../../templates', 'templates', { recursive: true, filter: (path) => !BUILT.test(path) });
asksForThese('templates');
cpSync('../../docs', 'docs', { recursive: true, filter: (path) => !NOT_PAGES.test(path) });
// The schemas of the files a desk's author writes, which are at the top: not the IPC messages.
for (const file of readdirSync('../../schemas').filter((name) => name.endsWith('.json'))) {
  cpSync(join('../../schemas', file), join('schemas', file));
}

/**
 * Has each template in `folder` ask for our packages of this version at least, in place of any: npm
 * leaves an older one that the desk has, which may lack what the template uses.
 * @param {string} folder
 */
function asksForThese(folder) {
  for (const name of readdirSync(folder, { recursive: true, encoding: 'utf8' })) {
    if (!name.endsWith('package.json')) continue;
    const file = join(folder, name);
    const text = readFileSync(file, 'utf8').replace(
      /"@qordia\/([\w-]+)": "\*"/g,
      (_, /** @type {string} */ ours) => `"@qordia/${ours}": ">=${versionOf(ours)}"`,
    );
    writeFileSync(file, text);
  }
}

/**
 * The version of our package `@qordia/<name>`.
 * @param {string} name
 */
function versionOf(name) {
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(`../${name}/package.json`, 'utf8'));
  return /** @type {{ version: string }} */ (parsed).version;
}
