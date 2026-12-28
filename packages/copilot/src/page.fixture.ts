/** What a person sees and does on the copilot's page. */

/** What the page shows: its text, or that of the first element that `selector` finds. */
export const says = (selector = 'main') => document.querySelector(selector)?.textContent ?? '';
export const all = (selector: string) => [...document.querySelectorAll(selector)];
export const texts = (selector: string) => all(selector).map(({ textContent }) => textContent);

export function press(name: string): void {
  const found = all('button').find(
    (it) => it.textContent === name || it.getAttribute('aria-label') === name,
  );
  if (found === undefined) throw new Error(`no button says ${name}: ${says('body')}`);
  (found as HTMLButtonElement).click();
}

/** Types `question` and presses Enter. */
export function ask(question: string): void {
  const box = document.querySelector('textarea');
  if (box === null) throw new Error('there is no box for a question');
  box.value = question;
  box.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }),
  );
}

/** The longest that an answer takes here, with all its steps, on a slow computer. */
const PATIENCE = 10_000;

/** Waits until it is `so`. */
export async function until(so: () => boolean): Promise<void> {
  const end = Date.now() + PATIENCE;
  while (!so()) {
    if (Date.now() > end) throw new Error(`the page still says: ${says('body')}`);
    await new Promise((next) => setTimeout(next, 20));
  }
}

/** Waits until the copilot has answered. */
export const answered = () => until(() => says('.composer button') === 'Ask');
