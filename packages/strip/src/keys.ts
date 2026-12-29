/**
 * The script the runtime injects into every frame of an app's page. It asks the desk for another tab on
 * the keys that the page has no use for. It does nothing in a frame of another site than the page.
 */
import { connectionOf } from '@qordia/protocol';

import { switchOf } from './switch';

const pressed = (event: KeyboardEvent): void => {
  const key = switchOf(event);
  if (key === undefined) {
    return;
  }
  // Once each listener of the page has had it, wherever the page put it.
  setTimeout(() => {
    if (!event.defaultPrevented) {
      connectionOf(window.top)
        ?.invoke('switch_tab', { key })
        .catch((error: unknown) => {
          console.warn('Qordia: the desk does not switch tabs', error);
        });
    }
  });
};
window.addEventListener('keydown', pressed, true);
