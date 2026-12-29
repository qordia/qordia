import type { StripAsk } from '@qordia/protocol';

/** The tabs of the strip, in their order. */
type Tabs = ReadonlyMap<string, { tab: HTMLElement; close: HTMLElement }>;

/** How far out of the strip the pointer takes a tab before it leaves it, in CSS pixels. */
const FAR = 24;

/**
 * Has the pointer take a tab of `list` to another place in it, and out of it. Tells `ask` of each, and of a
 * press that ends in the strip.
 */
export function dragTabs(list: HTMLElement, tabs: () => Tabs, ask: (ask: StripAsk) => void): void {
  let held: { instanceId: string; index: number } | undefined;
  const drop = () => {
    held = undefined;
  };
  list.addEventListener('pointerdown', ({ button, target, pointerId }) => {
    const on = target instanceof Node ? target : null;
    const all = [...tabs()];
    const index = all.findIndex(([, { tab, close }]) => tab.contains(on) && !close.contains(on));
    const [instanceId] = all[index] ?? [];
    if (button === 0 && instanceId !== undefined) {
      held = { instanceId, index };
      // The moves come here wherever the pointer goes, and so does the click.
      list.setPointerCapture(pointerId);
    }
  });
  list.addEventListener('pointermove', (at) => {
    // The page hears of no button that comes up while the session is locked.
    if (at.buttons === 0) {
      drop();
    }
    if (held === undefined) {
      return;
    }
    const { instanceId } = held;
    if (isFar(list.getBoundingClientRect(), at)) {
      drop();
      list.releasePointerCapture(at.pointerId);
      ask({ instanceId, what: 'drag' });
      return;
    }
    const index = placeAt(tabs(), at);
    if (index !== undefined && index !== held.index) {
      held.index = index;
      ask({ instanceId, what: 'place', index });
    }
  });
  list.addEventListener('pointerup', () => {
    if (held !== undefined) {
      ask({ instanceId: held.instanceId, what: 'page' });
    }
    drop();
  });
  list.addEventListener('lostpointercapture', drop);
}

function isFar({ left, top, right, bottom }: DOMRect, { clientX, clientY }: MouseEvent): boolean {
  const across = Math.max(left - clientX, clientX - right);
  const down = Math.max(top - clientY, clientY - bottom);
  return Math.max(across, down) > FAR;
}

/** The place of the tab that is above or below the pointer, or under it. */
function placeAt(tabs: Tabs, { clientX }: MouseEvent): number | undefined {
  const index = [...tabs.values()].findIndex(({ tab }) => {
    const { left, right } = tab.getBoundingClientRect();
    return left <= clientX && clientX < right;
  });
  return index === -1 ? undefined : index;
}
