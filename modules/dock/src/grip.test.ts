// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';

import { grip } from './grip';
import type { OwnStrings } from './strings';

describe("the dock's grip", () => {
  it('says where the user took the bar, which the menu may have moved in its window', () => {
    const dock = { drag: vi.fn(), release: vi.fn(), step: vi.fn() };
    const strings: OwnStrings = { locale: 'en', userLocale: 'en', dir: 'ltr', text: String };
    const main = document.createElement('main');
    main.getBoundingClientRect = () => new DOMRect(300, 400, 300, 52);
    const made = grip(strings, dock);
    made.setPointerCapture = vi.fn();
    main.append(made);
    const at = (x: number, y: number) => ({ clientX: x, clientY: y, screenX: x, screenY: y });
    made.dispatchEvent(new PointerEvent('pointerdown', at(310, 426)));
    made.dispatchEvent(new PointerEvent('pointermove', at(330, 426)));
    const moved = { x: 20, y: 0 };
    expect(dock.drag).toHaveBeenCalledWith({ x: 10, y: 26 }, { moved, beyond: moved });
  });
});
