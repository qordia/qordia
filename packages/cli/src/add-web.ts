/**
 * `qordia add app` and `qordia add module`: a new web app or web module of a desk, from the
 * templates, in a folder of its own that the desk's `npm run build` builds, named in its manifest.
 */
import { writeFileSync } from 'node:fs';

import { type Added, listed, moduleId, newFolder, readDesk } from './adding';
import { type Framework, writeApp } from './create';
import { engine } from './engine';
import { signAgain } from './sign';
import { filled, templateFolder, titleOf, writeTemplate } from './templates';

/**
 * Writes the app `name`, in `framework`, into `apps/<name>` beside the desk's manifest at
 * `manifest`, and lists it in the manifest's `apps`, its page the one its build writes.
 */
export function addApp(name: string, framework: Framework, manifest: string): Added {
  const folder = newFolder(manifest, 'apps', name, 'blotter');
  const { text, desk } = readDesk(manifest);
  const apps = Array.isArray(desk.apps) ? (desk.apps as { appId?: unknown }[]) : [];
  if (apps.some((app) => app.appId === name)) {
    throw new Error(`the desk has an app ${name} already: give another name`);
  }
  const title = titleOf(name);
  const entry = {
    appId: name,
    title,
    type: 'web',
    details: { url: `apps/${name}/dist/index.html` },
    // What the template's page shares.
    interop: {
      userChannels: { broadcasts: ['fdc3.instrument'], listensFor: ['fdc3.instrument'] },
    },
    window: { width: 420, height: 320 },
  };
  // Before anything is written, so a manifest it cannot change leaves no folder behind.
  const changed = listed(text, desk, 'apps', entry);
  writeApp(folder, name, title, framework);
  writeFileSync(manifest, changed);
  return { folder, notes: signAgain(manifest) };
}

/**
 * Writes the web module `name` into `modules/<name>` beside the desk's manifest at `manifest`, and
 * lists it in the manifest's `modules`, after Qordia's own if it listed none, which it had then.
 * Its id is `<desk id>.<name>`.
 */
export async function addModule(name: string, manifest: string): Promise<Added> {
  const folder = newFolder(manifest, 'modules', name, 'channel-log');
  const { text, desk, id: deskId } = readDesk(manifest);
  const id = await moduleId(deskId, name);
  const own = (await engine()).ownModules().map((source) => ({ source }));
  // `permissions`, so that the desk also opens from a web server, where a module must list them.
  const entry = { source: `./modules/${name}`, permissions: [] };
  const changed = listed(text, desk, 'modules', entry, own);
  const title = titleOf(name);
  writeTemplate(
    [templateFolder('module')],
    folder,
    filled({ name: `${deskId}-${name}`, id, title }),
  );
  writeFileSync(manifest, changed);
  return { folder, notes: signAgain(manifest) };
}
