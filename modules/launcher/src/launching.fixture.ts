import {
  type ModuleContext,
  type ModuleInfo,
  type ModuleManifest,
  defineModule,
} from '@qordia/module';
import { type DeskOptions, createDesk } from '@qordia/testing';
import { expect, vi } from 'vitest';

import manifest from '../qordia-module.json';
import launcher from './index';

type Desk = Parameters<typeof createDesk>[0];

/** A desk whose blotter may save workspaces. */
const desk: Desk = {
  platform: { id: 'test', name: 'Test' },
  apps: [
    {
      appId: 'blotter',
      title: 'Blotter',
      type: 'web',
      details: { url: 'blotter/index.html' },
      permissions: ['workspaces.manage'],
    },
    { appId: 'chart', title: 'Chart', type: 'web', details: { url: 'chart/index.html' } },
  ],
};
/** A module with a command it handles, and one it does not. */
const audit: ModuleManifest = {
  id: 'acme.audit',
  version: '1.0.0',
  engine: '*',
  title: 'Audit',
  main: 'index.js',
  contributes: {
    commands: [
      { id: 'acme.audit.show', title: 'Show the audit log' },
      { id: 'acme.audit.export', title: 'Export the audit log' },
    ],
  },
};

/** A permission a desk may grant a module. */
export type Permission = ModuleInfo['permissions'][number];

/**
 * A desk with the launcher and the audit module, where blotter is open and saved as the workspace
 * Morning, by `blotter`. `launched` lists each app the desk opened since, and `show` and `hide` watch the
 * launcher's window. The launcher asks for none of the permissions `withheld`, and the desk has the
 * strings and locale `given`, and the apps `more`.
 */
export async function launching(
  withheld: readonly Permission[] = [],
  given: DeskOptions = {},
  more: Desk['apps'] = [],
) {
  const own = manifest as ModuleManifest;
  const asks = (own.permissions ?? []).filter((asked) => !withheld.includes(asked));
  const launched: string[] = [];
  const audited = vi.fn();
  let context: ModuleContext | undefined;
  const watched = defineModule({
    ...launcher,
    activate(ctx) {
      context = ctx;
      return launcher.activate(ctx);
    },
  });
  const handles = defineModule({
    async activate({ commands }) {
      await commands.handle('acme.audit.show', audited);
    },
  });
  const started = await createDesk(
    { ...desk, apps: [...desk.apps, ...more] },
    {
      ...given,
      modules: [
        { manifest: { ...own, permissions: asks }, definition: watched },
        { manifest: audit, definition: handles },
      ],
      onLaunch: (appId) => {
        launched.push(appId);
      },
    },
  );
  const blotter = await started.connect('blotter');
  await blotter.workspaces.save('Morning');
  if (!context) throw new Error('the launcher has not activated');
  const show = vi.spyOn(context.window, 'show');
  const hide = vi.spyOn(context.window, 'hide');
  return { context, blotter, launched, show, hide, audited };
}

/** Shows the launcher with its command, as the tray does, once it has taken the keyboard. */
export async function show(context: ModuleContext): Promise<HTMLInputElement> {
  if (document.activeElement instanceof HTMLElement) {
    document.activeElement.blur();
  }
  await context.commands.execute('qordia.launcher.show');
  return vi.waitFor(() => {
    const search = document.querySelector<HTMLInputElement>('.q-launcher-search');
    expect(search).not.toBeNull();
    expect(document.activeElement).toBe(search);
    return search as HTMLInputElement;
  });
}

/** What the launcher lists now: each match's title, and its detail if it has one. */
export function listed(): string[] {
  const buttons = [...document.querySelectorAll('.q-pick-list button')];
  return buttons.map((button) => {
    const [title = '', detail] = [...button.children].map((part) => part.textContent);
    return detail === undefined ? title : `${title} (${detail})`;
  });
}

/** The result titled `title`. */
export function result(title: string): HTMLButtonElement {
  const buttons = [...document.querySelectorAll<HTMLButtonElement>('.q-pick-list button')];
  const found = buttons.find((button) => button.firstElementChild?.textContent === title);
  if (!found) throw new Error(`no result ${title}`);
  return found;
}

export function type(search: HTMLInputElement, text: string): void {
  search.value = text;
  search.dispatchEvent(new Event('input'));
}

export const press = (target: EventTarget, key: string, init: KeyboardEventInit = {}) =>
  target.dispatchEvent(new KeyboardEvent('keydown', { ...init, key, bubbles: true }));

/** What the launcher says now. */
export const said = () => document.querySelector('[role="status"]')?.textContent;

/** Lets what was picked, if anything was, do what it does. */
export const settle = () => new Promise((resolve) => setTimeout(resolve, 50));

/** Takes away what a test left on the page. */
export function cleanUp(): void {
  vi.restoreAllMocks();
  document.body.replaceChildren();
  document.adoptedStyleSheets = [];
  Reflect.deleteProperty(globalThis, 'fdc3');
  Reflect.deleteProperty(globalThis, '__QORDIA__');
}
