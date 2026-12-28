/**
 * `qordia dev`: a Vite dev server for each project an app of the desk is built from, and the desk's
 * manifest as `qordia.dev.json` beside it, its apps on those servers. That file differs from the
 * manifest only in those apps' URLs, each on its own line, so what the runtime says of a line of it
 * is of the same line of the manifest. Each module in a folder of the desk that Vite builds is
 * built again as it changes, which the runtime, started with `--dev`, reloads.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { createServer } from 'node:net';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

import { checkDesk, moduleFolders } from './engine';
import { editedJson } from './files';
import { listen } from './listen';
import { start, type Started } from './process';

/** The file `qordia dev` writes beside the manifest. */
const DEV_MANIFEST = 'qordia.dev.json';
/** The most folders between an app's page and the desk. */
const MOST_DEPTH = 32;
const READY_MS = 60_000;

/** An app of the manifest whose page a project of the desk builds. */
interface Built {
  /** Its place in `apps`. */
  readonly index: number;
  readonly project: string;
  /** Its page, from the project, as the dev server serves it. */
  readonly page: string;
}

/**
 * Starts a dev server for each project an app of the manifest at `manifest` is built from, and
 * writes `qordia.dev.json` with those apps on them. Gives the servers, once each answers.
 */
export async function serveApps(manifest: string): Promise<{ started: Started[]; file: string }> {
  const desk = dirname(manifest);
  const text = readFileSync(manifest, 'utf8');
  const built = builtApps(desk, JSON.parse(text) as { apps?: unknown });
  const projects = [...new Set(built.map((app) => app.project))];
  const ports = await freePorts(projects.length);
  const servers: Served[] = [];
  try {
    for (const [at, project] of projects.entries()) {
      servers.push(serve(desk, project, ports[at] ?? 0));
    }
    // Together, as each takes a second or so to start.
    await Promise.all(servers.map((server) => answers(server)));
  } catch (error) {
    await Promise.all(servers.map((server) => server.started.stop()));
    throw error;
  }
  const urls = new Map(servers.map((server) => [server.project, server.url]));
  let edited = text;
  for (const { index, project, page } of built) {
    const url = `${urls.get(project) ?? ''}${page}`;
    edited = editedJson(edited, ['apps', index, 'details', 'url'], url);
  }
  const file = join(desk, DEV_MANIFEST);
  writeFileSync(file, edited);
  return { started: servers.map((server) => server.started), file };
}

/**
 * Has the Vite of each module of the manifest at `manifest` whose package in its folder has Vite
 * build it, then build it again as it changes. Gives those builds once each has first built, so
 * the desk never starts before a module's files are there.
 */
export async function watchModules(manifest: string): Promise<Started[]> {
  const desk = dirname(manifest);
  const checked = await checkDesk(readFileSync(manifest), pathToFileURL(manifest).href);
  const folders = moduleFolders(checked)
    .map(({ url }) => fileURLToPath(url))
    .filter((folder) => builtByVite(folder));
  // Together, as each takes a second or so.
  const watched = await Promise.allSettled(folders.map((folder) => watchModule(desk, folder)));
  const started = watched.flatMap((each) => (each.status === 'fulfilled' ? [each.value] : []));
  const failed = watched.find((each): each is PromiseRejectedResult => each.status === 'rejected');
  if (failed !== undefined) {
    await Promise.all(started.map((each) => each.stop()));
    throw failed.reason as Error;
  }
  return started;
}

/** What `qordia dev` uses of Vite's API: a build that watches. */
interface Vite {
  build(config: { root: string; logLevel: 'warn'; build: { watch: object } }): Promise<unknown>;
}

/** A build that watches, which tells when each build ends or fails. */
interface Watcher {
  on(name: 'event', listener: (event: { code: string }) => void): unknown;
  close(): Promise<void>;
}

/** Has the Vite of the module in `folder` build it, and again as it changes, once it has built. */
async function watchModule(desk: string, folder: string): Promise<Started> {
  const api = pathToFileURL(resolveVite(desk, folder, 'vite')).href;
  const vite = (await import(api)) as Vite;
  const config = { root: folder, logLevel: 'warn', build: { watch: {} } } as const;
  const watcher = (await vite.build(config)) as Watcher;
  try {
    await new Promise<void>((built, failed) => {
      watcher.on('event', ({ code }) => {
        if (code === 'END') built();
        if (code === 'ERROR') {
          failed(
            new Error(
              `the module in ${relative(desk, folder)} did not build. What Vite said is above`,
            ),
          );
        }
      });
    });
  } catch (error) {
    await watcher.close();
    throw error;
  }
  let closed: () => void = () => undefined;
  const ended = new Promise<number>((done) => {
    closed = () => {
      done(0);
    };
  });
  const stop = async () => {
    await watcher.close();
    closed();
  };
  return { ended, stop };
}

/** Whether the package in `folder` builds with Vite. */
function builtByVite(folder: string): boolean {
  const file = join(folder, 'package.json');
  if (!existsSync(file)) return false;
  const { dependencies = {}, devDependencies = {} } = JSON.parse(readFileSync(file, 'utf8')) as {
    dependencies?: Record<string, string>;
    devDependencies?: Record<string, string>;
  };
  return 'vite' in dependencies || 'vite' in devDependencies;
}

/** The dev server of a project of the desk. */
interface Served {
  readonly project: string;
  readonly url: string;
  readonly started: Started;
}

/**
 * The apps of `manifest` in `desk` whose page is in a project of the desk with a package.json. An npm
 * package that is an app, such as `@qordia/copilot`, is built already.
 */
function builtApps(desk: string, manifest: { apps?: unknown }): Built[] {
  const apps = Array.isArray(manifest.apps) ? (manifest.apps as unknown[]) : [];
  const built: Built[] = [];
  apps.forEach((app, index) => {
    const url = (app as { details?: { url?: unknown } } | null)?.details?.url;
    if (typeof url !== 'string' || /^[a-z][a-z0-9+.-]*:/i.test(url)) return;
    const page = resolve(desk, url);
    if (relative(desk, page).split(sep).includes('node_modules')) return;
    const project = projectOf(desk, page);
    if (project === undefined) return;
    // What Vite builds into dist/, its dev server serves from the project.
    const path = relative(project, page).split(sep).join('/');
    built.push({ index, project, page: path.replace(/^dist\//, '') });
  });
  return built;
}

/** The folder between `desk` and `page` nearest the page that holds a package.json. */
function projectOf(desk: string, page: string): string | undefined {
  let folder = dirname(page);
  for (let depth = 0; depth < MOST_DEPTH && folder.startsWith(desk + sep); depth += 1) {
    if (existsSync(join(folder, 'package.json'))) return folder;
    folder = dirname(folder);
  }
  return undefined;
}

/** Starts the dev server of `project` at `port`, with the Vite that Node.js finds for it. */
function serve(desk: string, project: string, port: number): Served {
  const vite = viteOf(desk, project);
  const args = [vite, '--host', '127.0.0.1', '--port', String(port), '--strictPort'];
  const started = start(process.execPath, args, {
    cwd: project,
    stdio: ['ignore', 'ignore', 'inherit'],
  });
  return { project, url: `http://127.0.0.1:${String(port)}/`, started };
}

/** Vite's program, as Node.js finds its package from `project`. */
function viteOf(desk: string, project: string): string {
  return join(dirname(resolveVite(desk, project, 'vite/package.json')), 'bin', 'vite.js');
}

/** `request`, Vite or a file of its package, as Node.js finds it from `project`. */
function resolveVite(desk: string, project: string, request: string): string {
  try {
    return createRequire(join(project, 'package.json')).resolve(request);
  } catch {
    throw new Error(
      `${relative(desk, project)} has no Vite. Run npm install in the desk, and add Vite to the ` +
        'project if it has none',
    );
  }
}

/** Waits until `server` answers, or fails if it ends first or it takes a minute. */
async function answers({ url, started, project }: Served): Promise<void> {
  const until = Date.now() + READY_MS;
  const server = { ended: false };
  const ended = () => {
    server.ended = true;
  };
  // Also if it never started, as when its program cannot run.
  void started.ended.then(ended, ended);
  while (Date.now() < until && !server.ended) {
    try {
      await fetch(url, { signal: AbortSignal.timeout(2_000) });
      return;
    } catch {
      await new Promise((done) => setTimeout(done, 250));
    }
  }
  await started.stop();
  throw new Error(`the dev server of ${project} did not start. What it said is above`);
}

/** `count` ports free on 127.0.0.1, each another, as all are held until all are found. */
async function freePorts(count: number): Promise<number[]> {
  const servers = Array.from({ length: count }, () => createServer());
  try {
    return await Promise.all(servers.map((server) => listen(server, 0)));
  } finally {
    await Promise.all(servers.map((server) => new Promise((closed) => server.close(closed))));
  }
}
