import { adoptKit } from '@qordia/ui-kit';

import { noModelCard } from './cards';
import { followChannel } from './channel';
import { createStrip } from './composer';
import type { Desk } from './desk';
import { el } from './dom';
import { hasModel } from './model';
import { settings } from './setting';
import { ownStrings } from './strings';
import { STYLE } from './style';
import { CopilotWindow } from './window';

/** Opens the copilot in the page, on `desk`. */
export async function startCopilot(desk: Desk): Promise<void> {
  const strings = ownStrings(navigator.languages);
  const { title } = await desk.app.getManifest();
  document.title = title;
  document.documentElement.lang = strings.locale;
  document.documentElement.dir = strings.dir;
  adoptKit(STYLE);

  const endpoints = await desk.gateway.endpoints();
  const endpoint = endpoints.find(hasModel);
  if (endpoint === undefined) {
    document.body.replaceChildren(el('main', 'conversation', noModelCard(strings, title)));
    return;
  }
  const strip = createStrip(strings);
  const tools = await desk.agent.tools();
  const reads = new Set(tools.filter(({ risk }) => risk === 'read').map(({ name }) => name));
  const window = new CopilotWindow(strings, desk, endpoint, reads, (asks) =>
    settings(desk, title, endpoint, endpoints, { seen: strip.seen, ...asks }),
  );
  const sees = tools.some(({ name }) => name === 'get_context');
  window.show(sees ? strip.element : undefined);
  if (sees) {
    await followChannel(desk.fdc3, (shared) => {
      strip.show(shared);
      window.sees(shared);
    });
  }
}
