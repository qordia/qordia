/**
 * How many frames it takes until the screen shows the page at its new size: the first is drawn at that
 * size, and WebView2 shows a frame up to two later. Filmed on a dock as high as a 4K screen, at 144 Hz.
 */
const FRAMES = 3;
/** How long to wait for the page to get another size, in milliseconds. */
const LONGEST = 250;

/** How large the page is now. */
export function pageSize(): string {
  return [globalThis.innerWidth, globalThis.innerHeight].join();
}

/** Resolves once the screen shows the page at another size than `before`, or after a while if it gets none. */
export function redrawn(before: string): Promise<void> {
  return new Promise((resolve) => {
    let left = FRAMES;
    let next = 0;
    const timer = setTimeout(() => {
      cancelAnimationFrame(next);
      resolve();
    }, LONGEST);
    const drawn = (): void => {
      if (pageSize() !== before) {
        left -= 1;
      }
      if (left === 0) {
        clearTimeout(timer);
        resolve();
      } else {
        next = requestAnimationFrame(drawn);
      }
    };
    next = requestAnimationFrame(drawn);
  });
}
