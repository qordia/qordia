// What the page of `@qordia/copilot` holds: its build puts the npm packages that it uses into it, so npm
// installs none of them beside it, and nothing else tells of them.
import { bundledNotices } from '../licences.mjs';

/** The notices of the npm packages in the copilot's page. */
export async function copilotPackages() {
  // Imported here, as jobs of the release with no node_modules import this file too.
  const { build } = await import('esbuild');
  const { metafile } = await build({
    entryPoints: ['packages/copilot/src/main.ts'],
    bundle: true,
    write: false,
    metafile: true,
    outdir: 'packages/copilot/dist',
    format: 'esm',
    splitting: true,
    platform: 'browser',
    conditions: ['@qordia/source'],
  });
  return bundledNotices(metafile);
}
