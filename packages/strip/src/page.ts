/** The script of the strip's page, which the runtime serves to its own windows alone. */
import type { StripState } from '@qordia/protocol';
import { tauri } from '@qordia/protocol/tauri';

import { createStrip } from './strip';

const failed = (error: unknown): void => {
  console.warn('Qordia: the desk does not answer the strip', error);
};
const list = document.querySelector<HTMLElement>('[role=tablist]');
if (list !== null) {
  const show = createStrip(list, (ask) => {
    tauri.invoke('ask_strip', { ask }).catch(failed);
  });
  const channel = tauri.channel((state) => {
    show(state as StripState);
  });
  tauri.invoke('watch_strip', { channel }).catch(failed);
}
