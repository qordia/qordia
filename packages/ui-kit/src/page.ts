/**
 * Answers a function that runs `task`, one run at a time: calls made while it runs make it run
 * once more after. Each failure goes to `failed`.
 */
export function serially(task: () => Promise<void>, failed: (error: unknown) => void): () => void {
  let turn = Promise.resolve();
  let due = false;
  const run = (): Promise<void> => {
    due = false;
    return task();
  };
  return () => {
    if (!due) {
      due = true;
      // Run even after `failed` threw.
      turn = turn.then(run, run).catch(failed);
    }
  };
}

/**
 * Answers what logs that `who`, such as `the dock`, could not do something: `failed('hide')` is a
 * handler, for a promise's `catch` say, that logs "Qordia: the dock could not hide" and the error.
 */
export function failures(who: string): (doing: string) => (error: unknown) => void {
  return (doing) => (error) => {
    console.error(`Qordia: ${who} could not ${doing}`, error);
  };
}

/** Calls `changed` each time the page's scale changes, as when its window moves monitor. */
export function onScaleChange(changed: () => void): void {
  const current = () => matchMedia(`(resolution: ${String(globalThis.devicePixelRatio)}dppx)`);
  let scale = current();
  const heard = (): void => {
    scale.removeEventListener('change', heard);
    scale = current();
    scale.addEventListener('change', heard);
    changed();
  };
  scale.addEventListener('change', heard);
}

/**
 * Replaces the children of `parent` with `children`, and gives the keyboard back to the new
 * element with the `data-key` of the one that had it.
 */
export function redraw(parent: HTMLElement, children: readonly HTMLElement[]): void {
  const had = document.activeElement;
  const key = had instanceof HTMLElement && parent.contains(had) ? had.dataset['key'] : undefined;
  parent.replaceChildren(...children);
  if (key !== undefined) {
    focusKey(parent, key);
  }
}

/** Gives the keyboard to the element in `parent` with the `data-key` `key`, if there is one. */
export function focusKey(parent: HTMLElement, key: string): void {
  const all = parent.querySelectorAll<HTMLElement>('[data-key]');
  [...all].find((element) => element.dataset['key'] === key)?.focus();
}
