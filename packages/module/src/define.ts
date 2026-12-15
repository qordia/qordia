import type { DesktopAgent } from '@finos/fdc3-standard';
import { type Catalogs, type OwnCatalogs, type Strings, createStrings } from '@qordia/i18n';
import { createPlatform, theme } from '@qordia/platform';
import {
  type Connection,
  type ModuleInfo,
  QordiaError,
  type StringsInfo,
  type ThemeState,
  connection,
} from '@qordia/protocol';

import { createContext, type ModuleContext } from './context';

/** A module's code, whose own strings have the names `Name`. */
export interface ModuleDefinition<Name extends string = string> {
  /**
   * Runs once, as the module's window loads. Its window opens when someone signs in to the desk, or
   * as the desk starts if it has no sign-in, and starts hidden.
   */
  activate(context: ModuleContext<Name>): void | Promise<void>;
  /**
   * Runs once, after `activate` has, when the user signs out, whose session's module windows close
   * a second later, or when the page goes away, as when the desk quits. The page may be gone before
   * a promise it returns settles.
   */
  deactivate?(): void | Promise<void>;
  /**
   * The module's own strings, by locale, then by name: English (`en`) at least, such as
   * `{ en: { apps: 'Apps' } }`. The desk's theme and string packages may give others over them, by
   * the module's id and the name, such as `qordia.dock.apps`. The module reads them as
   * `ctx.strings`, which takes only the names of the English.
   */
  strings?: OwnCatalogs<Name>;
}

/**
 * Runs `definition` in a module's window. Anywhere else, such as in an app's window or a test, it
 * only returns `definition`.
 */
export function defineModule<Name extends string = string>(
  definition: ModuleDefinition<Name>,
): ModuleDefinition<Name> {
  const { fdc3 } = globalThis as { fdc3?: DesktopAgent };
  if (fdc3 !== undefined) {
    start(definition, fdc3).catch((error: unknown) => {
      console.error('Qordia: the module failed to start', error);
    });
  }
  return definition;
}

/**
 * Runs `definition` as the module whose page has `connection` and `fdc3`, and resolves once its
 * `activate` has, with what ends the page: it runs `deactivate` if the page going away or the user
 * signing out has not. `defineModule` does this in a module's window, and `@qordia/testing` on a
 * test desk, which ends the page when the desk loads its window again.
 */
export async function runModule(
  definition: ModuleDefinition,
  connection: Connection,
  fdc3: DesktopAgent,
): Promise<() => void> {
  const module = await connection.invoke<ModuleInfo | null>('current_module');
  if (module === null) {
    const message = "this page is an app's, not a module's";
    throw new QordiaError({ code: 'invalid_input', message });
  }
  const strings = await stringsOf(connection, definition.strings ?? {});
  return run(definition, module, connection, fdc3, strings);
}

/** Runs `definition` on the page, if it is a module's: not an app's, or outside the runtime. */
async function start(definition: ModuleDefinition, fdc3: DesktopAgent): Promise<void> {
  const module = await connection
    .invoke<ModuleInfo | null>('current_module')
    .catch((error: unknown) => {
      if (QordiaError.from(error).code === 'unavailable') {
        return null;
      }
      throw error;
    });
  if (module !== null) {
    theme.subscribe(markBackdrop).catch((error: unknown) => {
      console.error('Qordia: the module page cannot follow the backdrop', error);
    });
    const strings = await stringsOf(connection, definition.strings ?? {});
    document.documentElement.lang = strings.locale;
    document.documentElement.dir = strings.dir;
    document.title = module.title;
    await run(definition, module, connection, fdc3, strings);
  }
}

/**
 * Keeps `data-q-backdrop` on a module page's root element while the desk shows a backdrop behind
 * module windows, naming it, such as `mica`: the page then leaves its background clear, and paints
 * it otherwise. `@qordia/ui-kit` does so.
 */
function markBackdrop({ backdrop }: ThemeState): void {
  const root = document.documentElement;
  if (backdrop === 'none') {
    root.removeAttribute('data-q-backdrop');
  } else {
    root.setAttribute('data-q-backdrop', backdrop);
  }
}

async function run(
  definition: ModuleDefinition,
  module: ModuleInfo,
  connection: Connection,
  fdc3: DesktopAgent,
  strings: Strings,
): Promise<() => void> {
  await definition.activate(createContext(module, connection, fdc3, strings));
  if (definition.deactivate === undefined) {
    return () => undefined;
  }
  let active = true;
  const deactivate = (): void => {
    if (!active) {
      return;
    }
    active = false;
    new Promise<void>((resolve) => {
      resolve(definition.deactivate?.());
    }).catch((error: unknown) => {
      console.error(`Qordia: module ${module.id} failed to deactivate`, error);
    });
  };
  // A page the desk opened for a slot shows while nobody is signed in, so it goes on.
  if (module.slot === undefined) {
    await createPlatform(connection).auth.onSignOut(deactivate);
  }
  if ('addEventListener' in globalThis) {
    globalThis.addEventListener('pagehide', deactivate);
  }
  return deactivate;
}

/**
 * The module's strings: those the desk gives it over its `own`, in the user's locale, or its own
 * English on a desk that gives none, so a module always starts.
 */
async function stringsOf(connection: Connection, own: Catalogs): Promise<Strings> {
  const given = await connection.invoke<StringsInfo>('get_strings').catch((error: unknown) => {
    console.warn('Qordia: the desk gives the module no strings, so it shows its own', error);
    return { chain: ['en'], strings: {} };
  });
  return createStrings(given.chain, given.strings, own);
}
