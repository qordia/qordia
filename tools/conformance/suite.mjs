// The FINOS FDC3 3.0 conformance suite: fetched from the FDC3 repository, built, served on
// localhost, and listed in a desk manifest for the runtime.
import { execFileSync } from 'node:child_process';
import { createReadStream, existsSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, resolve, sep } from 'node:path';

import { listen, run } from '../runtime/programs.mjs';

/** FDC3 v3.0, whose `toolbox/fdc3-conformance` tests FDC3 3.0. */
const FDC3_REPO = 'https://github.com/finos/FDC3';
const FDC3_COMMIT = 'ddb820e4ba52e0c078f59bac90ea980cf54303e2';
/** The suite has no lockfile, so npm takes its dependencies as they were at its release. */
const RELEASED = '2026-10-27';

export const DIR = 'target/conformance';
const CHECKOUT = `${DIR}/fdc3`;
export const SUITE = `${CHECKOUT}/toolbox/fdc3-conformance`;
/** The suite's tests bundled for Node.js, in its folder, so they find its mocha, chai and FDC3. */
export const TESTS = `${SUITE}/node/tests.mjs`;
/** Where the suite's app directory says its apps are. The harness serves them itself. */
const PUBLISHED = 'https://fdc3.finos.org/toolbox/fdc3-conformance/';

/** Fetches the suite at the pinned commit, installs its dependencies once, and builds it. */
export function buildSuite() {
  if (head() !== FDC3_COMMIT) {
    // Always, as CI's cache keeps the folders of `target` without their files. In an empty `.git`,
    // git would take the repository around it, which is ours, and check FDC3 out over it.
    run('git', ['init', '--quiet', CHECKOUT], '.');
    // Vite reads the suite's tsconfig, and the ones it extends and refers to.
    const paths = [
      '/toolbox/fdc3-conformance/',
      '/tsconfig.root.json',
      '/packages/*/tsconfig.json',
    ];
    run('git', ['sparse-checkout', 'set', '--no-cone', ...paths], CHECKOUT);
    const fetch = ['fetch', '--quiet', '--depth=1', '--filter=blob:none', FDC3_REPO, FDC3_COMMIT];
    run('git', fetch, CHECKOUT);
    run('git', ['checkout', '--quiet', '--force', 'FETCH_HEAD'], CHECKOUT);
    // What npm and the build left of another version.
    run('git', ['clean', '-ffdxq'], CHECKOUT);
  }
  if (!existsSync(`${SUITE}/node_modules`)) {
    const install = ['install', '--ignore-scripts', '--no-audit', '--no-fund'];
    run('npm', [...install, `--before=${RELEASED}`], SUITE);
  }
  // Its `build` script also typechecks, against packages this checkout leaves out.
  run('npx', ['vite', 'build'], SUITE);
  run('npm', ['run', 'copy'], SUITE);
}

/** @returns {string} */
function head() {
  try {
    const args = ['--git-dir=.git', 'rev-parse', 'HEAD'];
    return execFileSync('git', args, { cwd: CHECKOUT, encoding: 'utf8' }).trim();
  } catch {
    return '';
  }
}

/** @typedef {{ applications: Record<string, unknown>[] }} Directory */

/**
 * Writes the desk manifest for the suite's apps, served at `origin`, and returns its path. The
 * apps are the suite's own AppD records with two changes: their URLs point at `origin`, and an
 * app with no `title` takes its `name`, since a desk needs one. `overBridge`, the app that runs the
 * tests, `Conformance1`, is a program on the desk's bridge, and the desk opens no window of its own.
 * @param {string} origin
 * @param {boolean} overBridge
 */
export function writeDesk(origin, overBridge) {
  const directory = readFileSync(`${SUITE}/static/directories/website-conformance.json`, 'utf8');
  const local = directory.replaceAll(PUBLISHED, `${origin}/`);
  /** @type {unknown} */
  const parsed = JSON.parse(local);
  const { applications } = /** @type {Directory} */ (parsed);
  const apps = applications.map((app) => {
    const titled = { title: app['name'], ...app };
    return overBridge && app['appId'] === 'Conformance1'
      ? { ...titled, type: 'other', details: {} }
      : titled;
  });
  const platform = { id: 'fdc3-conformance', name: 'FDC3 Conformance' };
  const start = { id: 'conformance', title: 'Conformance', apps: [{ appId: 'Conformance1' }] };
  const desk = overBridge
    ? { platform, apps }
    : { platform: { ...platform, startWorkspace: start.id }, apps, workspaces: [start] };
  const path = `${DIR}/qordia.json`;
  writeFileSync(path, JSON.stringify(desk, null, 2));
  return path;
}

/** @type {Record<string, string>} */
const TYPES = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.map': 'application/json',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
};

/**
 * Serves the built suite on a free port of 127.0.0.1.
 * @returns {Promise<{ origin: string, close: () => void }>}
 */
export async function serveSuite() {
  const root = resolve(SUITE, 'dist');
  const server = createServer((request, response) => {
    const path = within(root, request.url ?? '/');
    if (path === undefined || !existsSync(path) || !statSync(path).isFile()) {
      response.writeHead(404).end();
      return;
    }
    const type = TYPES[extname(path)] ?? 'application/octet-stream';
    response.writeHead(200, { 'content-type': type, 'cache-control': 'no-store' });
    createReadStream(path).pipe(response);
  });
  const port = await listen(server);
  return { origin: `http://127.0.0.1:${String(port)}`, close: () => server.close() };
}

/**
 * The file under `root` that a request for `url` names, or nothing for a path outside it.
 * @param {string} root
 * @param {string} url
 */
function within(root, url) {
  try {
    const { pathname } = new URL(url, 'http://127.0.0.1');
    const path = resolve(root, `.${decodeURIComponent(pathname)}`);
    return path.startsWith(root + sep) ? path : undefined;
  } catch {
    // A malformed escape.
    return undefined;
  }
}
