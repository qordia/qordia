/** The script of the strip's page, which the runtime serves to its own windows alone. */
import type { StripState } from '@qordia/protocol';
import { tauri } from '@qordia/protocol/tauri';

import { createStrip } from './strip';

const failed = (error: unknown): void => {
  console.warn('Qordia: the desk does not answer the strip', error);
};
let last: Promise<unknown> = Promise.resolve();
/** Calls the desk once it has answered the call before, as it may do two at once in any order. */
const call = (command: string, args: Record<string, unknown>): void => {
  last = last.then(() => tauri.invoke(command, args)).catch(failed);
};
const list = document.querySelector<HTMLElement>('[role=tablist]');
if (list !== null) {
  const show = createStrip(
    list,
    (ask) => {
      call('ask_strip', { ask });
    },
    (layout) => {
      call('lay_strip', { layout });
    },
  );
  const channel = tauri.channel((state) => {
    show(state as StripState);
  });
  call('watch_strip', { channel });
}
