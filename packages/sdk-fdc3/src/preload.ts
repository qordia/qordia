/**
 * The script the runtime injects into every app window, before the app's own scripts. The
 * runtime defines `QORDIA_IDENTITY`, the window's app instance, and `QORDIA_VARIABLES`, the desk's
 * theme for its pages or null when they take none, in a function scope around it.
 */
import type { AppIdentifier } from '@finos/fdc3-standard';
import { createConnection, installConnection } from '@qordia/protocol';
import { tauri } from '@qordia/protocol/tauri';

import { createDesktopAgent } from './api/v3';
import { install } from './core/install';
import { type Variables, installTheme } from './theme';

declare const QORDIA_IDENTITY: AppIdentifier;
declare const QORDIA_VARIABLES: Variables | null;

const loaded = new Promise((resolve) => {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', resolve, { once: true });
  } else {
    resolve(undefined);
  }
});
const connection = createConnection(tauri);
installConnection(connection);
install(window, QORDIA_IDENTITY, tauri, loaded, createDesktopAgent);
if (QORDIA_VARIABLES !== null) {
  installTheme(document, connection, QORDIA_VARIABLES);
}
