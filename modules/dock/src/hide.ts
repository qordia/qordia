/** How long the pointer stays away before the dock hides, in milliseconds. */
export const HIDE_AFTER = 600;

/** Whether a dock that hides itself should be hidden now. */
export interface Hider {
  readonly hidden: boolean;
  /** Shows the dock, until the pointer is away again. */
  reveal(): void;
}

/**
 * Hides the dock while `enabled` says it hides itself: once the pointer has been away from its
 * page for `HIDE_AFTER` and another window is active, as the taskbar does; it shows again when the
 * pointer or the keyboard comes back. Calls `changed` each time it turns.
 */
export function hider(enabled: () => boolean, changed: () => void): Hider {
  let hidden = false;
  let inside = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const turn = (to: boolean): void => {
    if (hidden !== to) {
      hidden = to;
      changed();
    }
  };
  const later = (): void => {
    clearTimeout(timer);
    timer = setTimeout(() => {
      if (enabled() && !inside && !document.hasFocus()) {
        turn(true);
      }
    }, HIDE_AFTER);
  };
  const root = document.documentElement;
  root.addEventListener('pointerenter', () => {
    inside = true;
    clearTimeout(timer);
    turn(false);
  });
  root.addEventListener('pointerleave', () => {
    inside = false;
    later();
  });
  globalThis.addEventListener('blur', later);
  globalThis.addEventListener('focus', () => {
    turn(false);
  });
  return {
    get hidden() {
      return hidden;
    },
    reveal() {
      hidden = false;
      later();
    },
  };
}
