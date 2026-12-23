/**
 * The script the runtime injects into every app window, before the app's own scripts. The
 * runtime defines `QORDIA_IDENTITY`, the window's app instance, `QORDIA_APPROVAL_WAIT_MS`, how much
 * longer its requests may wait as it is an agent, or 0, and `QORDIA_THEME`, the desk's theme for its
 * pages or null when they take none, in a function scope around it.
 */
import type { AppIdentifier } from '@finos/fdc3-standard';
import { createConnection, installConnection } from '@qordia/protocol';
import { tauri } from '@qordia/protocol/tauri';

import { createDesktopAgent } from './api/v3';
import { install } from './core/install';
import { type PageTheme, installFonts, installTheme } from './theme';

declare const QORDIA_IDENTITY: AppIdentifier;
declare const QORDIA_APPROVAL_WAIT_MS: number;
declare const QORDIA_THEME: PageTheme | null;

const loaded = new Promise((resolve) => {
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', resolve, { once: true });
  } else {
    resolve(undefined);
  }
});
const connection = createConnection(tauri);
installConnection(connection);
install(window, QORDIA_IDENTITY, tauri, loaded, (messaging, chooseIntent) =>
  createDesktopAgent(messaging, chooseIntent, QORDIA_APPROVAL_WAIT_MS),
);
if (QORDIA_THEME !== null) {
  installTheme(document, connection, QORDIA_THEME.variables);
  installFonts(document, QORDIA_THEME.fonts);
}
