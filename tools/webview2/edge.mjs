// `node tools/webview2/edge.mjs <beta | dev>` installs the newest Edge of that channel, whose
// WebView2 the runtime then runs on with `WEBVIEW2_RELEASE_CHANNELS`: its enterprise MSI for
// Windows x64, as Microsoft lists it, checked by the SHA-256 listed beside it. For the weekly run
// against WebView2's previews (.github/workflows/webview2.yml); it changes the computer it runs on.
import { execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { downloadChecked } from '../runtime/programs.mjs';

/**
 * @typedef {{ ArtifactName: string, Location: string, Hash: string }} Artifact
 * @typedef {{
 *   Platform: string, Architecture: string, ProductVersion: string, PublishedTime: string,
 *   Artifacts: Artifact[]
 * }} Release
 * @typedef {{ Product: string, Releases: Release[] }} Product
 */

const PRODUCTS = 'https://edgeupdates.microsoft.com/api/products';
const CHANNELS = new Map([
  ['beta', 'Beta'],
  ['dev', 'Dev'],
]);
/** What msiexec gives when it installed, and Windows must restart for all of it to apply. */
const RESTART = 3010;

const product = CHANNELS.get(process.argv[2] ?? '');
if (product === undefined) throw new Error('Name a channel: beta or dev.');
const listed = await fetch(PRODUCTS);
if (!listed.ok) throw new Error(`${PRODUCTS}: ${String(listed.status)}`);
const products = /** @type {Product[]} */ (await listed.json());
const release = products
  .find((each) => each.Product === product)
  ?.Releases.filter((each) => each.Platform === 'Windows' && each.Architecture === 'x64')
  .toSorted((a, b) => b.PublishedTime.localeCompare(a.PublishedTime))[0];
const msi = release?.Artifacts.find((each) => each.ArtifactName === 'msi');
if (release === undefined || msi === undefined) {
  throw new Error(`${PRODUCTS} lists no MSI of Edge ${product} for Windows x64`);
}
console.log(`Downloading Edge ${product} ${release.ProductVersion} from ${msi.Location}`);
const bytes = await downloadChecked(msi.Location, msi.Hash, `the MSI of Edge ${product}`);
const file = join(mkdtempSync(join(tmpdir(), 'edge-')), 'edge.msi');
writeFileSync(file, bytes);
try {
  execFileSync('msiexec', ['/i', file, '/qn', '/norestart'], { stdio: 'inherit' });
} catch (error) {
  if (/** @type {{ status?: number }} */ (error).status !== RESTART) throw error;
}
console.log(`Edge ${product} ${release.ProductVersion} is installed.`);
