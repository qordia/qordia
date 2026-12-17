/**
 * Qordia's intent resolver: when more than one app or window can handle an intent, it asks the
 * user which, one choice at a time.
 *
 * @packageDocumentation
 */
import { type Choice, type ChoiceRequest, type ThisWindow, defineModule } from '@qordia/module';
import { adoptKit, button, failures, pickList, tokenVar } from '@qordia/ui-kit';

import { type OwnStrings, english } from './strings';

const failed = failures('the intent resolver');

/** The compact layout puts each choice's app and where it would open on one line. */
const STYLE = `
.q-resolver-compact .q-pick-list button { flex-direction: row; align-items: baseline;
  gap: ${tokenVar('space.sm')}; padding-block: ${tokenVar('space.xs')}; }
`;

/** Where `choice` would go, told apart from the others. */
export function place(
  { displayName: intent, window, program }: Choice,
  strings: OwnStrings,
): string {
  if (program !== undefined) {
    return strings.text('program', { intent, number: program.ordinal });
  }
  if (window === undefined) {
    return strings.text('newWindow', { intent });
  }
  const { ordinal: number, channel, focused } = window;
  if (channel === null) {
    return strings.text(focused ? 'windowInUse' : 'window', { intent, number });
  }
  const values = { intent, number, channel };
  return strings.text(focused ? 'windowOnChannelInUse' : 'windowOnChannel', values);
}

/** Shows `request`, whose answer goes to `answer`. */
function render(
  request: ChoiceRequest,
  answer: (index: number | null) => void,
  strings: OwnStrings,
): void {
  const heading = document.createElement('h1');
  heading.className = 'q-heading';
  heading.id = 'q-resolver-heading';
  heading.textContent = strings.text('openWith');
  const from = document.createElement('p');
  from.className = 'q-muted';
  from.id = 'q-resolver-from';
  from.textContent = strings.text('from', { app: request.requester.title });
  const items = request.choices.map((choice) => ({
    title: choice.app.title,
    detail: place(choice, strings),
  }));
  const cancel = button(strings.text('cancel'), 'q-button', () => {
    answer(null);
  });
  const actions = document.createElement('div');
  actions.className = 'q-actions';
  actions.append(cancel);
  const list = pickList(items, strings.text('apps'), answer);
  // A dialog, so that screen readers read the question before the first choice.
  const dialog = document.createElement('div');
  dialog.setAttribute('role', 'dialog');
  dialog.setAttribute('aria-labelledby', heading.id);
  dialog.setAttribute('aria-describedby', from.id);
  dialog.append(heading, from, list, actions);
  document.body.replaceChildren(dialog);
}

/** Puts `window` in the middle of the primary monitor, clear of the taskbar. */
async function centre(window: ThisWindow): Promise<void> {
  const [primary] = await window.monitors();
  if (primary !== undefined) {
    const { x, y, width, height } = primary.work;
    // The outer size, as the user may have zoomed the page, which changes the inner one.
    const position = {
      x: x + (width - globalThis.outerWidth) / 2,
      y: y + (height - globalThis.outerHeight) / 2,
    };
    await window.setBounds({ position });
  }
}

/**
 * Asks the user `request` in `window`, in `strings`: the index of their pick, or `null` once they
 * cancel, with Escape too, or `cancelled` aborts.
 */
async function ask(
  request: ChoiceRequest,
  cancelled: AbortSignal,
  window: ThisWindow,
  strings: OwnStrings,
): Promise<number | null> {
  let answer: (index: number | null) => void = () => undefined;
  const answered = new Promise<number | null>((resolve) => {
    answer = resolve;
  });
  const escape = (event: KeyboardEvent): void => {
    if (event.key === 'Escape') {
      answer(null);
    }
  };
  const abort = (): void => {
    answer(null);
  };
  if (cancelled.aborted) {
    return null;
  }
  render(request, answer, strings);
  document.addEventListener('keydown', escape);
  cancelled.addEventListener('abort', abort);
  try {
    await window.show({ focus: true });
    document.querySelector('button')?.focus();
    return await answered;
  } finally {
    document.removeEventListener('keydown', escape);
    cancelled.removeEventListener('abort', abort);
  }
}

export default defineModule({
  strings: { en: english },
  async activate({ intents, settings, window, strings }) {
    adoptKit(STYLE);
    // One choice at a time, in the order they come; the window hides once none waits.
    let turn = Promise.resolve();
    let waiting = 0;
    let shown = false;
    const next = async (request: ChoiceRequest, cancelled: AbortSignal) => {
      if (cancelled.aborted) {
        return null;
      }
      if (!shown) {
        shown = true;
        await centre(window).catch(failed('centre itself'));
      }
      const layout = await settings.get('layout').catch(failed('read its layout'));
      document.body.classList.toggle('q-resolver-compact', layout === 'compact');
      return ask(request, cancelled, window, strings);
    };
    const done = async (): Promise<void> => {
      waiting -= 1;
      if (waiting === 0) {
        shown = false;
        document.body.replaceChildren();
        await window.hide().catch(failed('hide'));
      }
    };
    await intents.onChoose((request, cancelled) => {
      waiting += 1;
      const answer = turn.then(() => next(request, cancelled));
      turn = answer.then(done, done);
      return answer;
    });
  },
});
