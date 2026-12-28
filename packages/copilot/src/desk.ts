/** What the desk gives the copilot's window: FDC3 and `@qordia/platform`. */
import type { DesktopAgent } from '@finos/fdc3';
import type { Gateway, State, ThisAgent, ThisApp } from '@qordia/platform';

export interface Desk {
  fdc3: DesktopAgent;
  agent: ThisAgent;
  app: Pick<ThisApp, 'getManifest'>;
  gateway: Gateway;
  state: Pick<State, 'get' | 'set' | 'delete'>;
}
