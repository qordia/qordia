/** What asks something of the user in the middle of a chat, and what tells them why it cannot go on. */
import { QordiaError } from '@qordia/platform';
import { button } from '@qordia/ui-kit';

import { MOST_STEPS } from './chat';
import { el } from './dom';
import type { OwnStrings } from './strings';

/** What a button of a card says, and what it does once it has taken the card away. */
type Action = [text: string, act: () => void];

function card(title: string, body: HTMLElement[], ...actions: Action[]): HTMLElement {
  const made = el('section', 'card', el('h2', '', title), ...body);
  const buttons = actions.map(([text, act]) =>
    button(text, 'q-button', () => {
      made.remove();
      act();
    }),
  );
  if (buttons.length > 0) made.append(el('div', 'actions', ...buttons));
  return made;
}

/** Why a question has no answer from the model of `endpoint`, and a button to try `again`. */
export function failureCard(
  strings: OwnStrings,
  error: unknown,
  endpoint: string,
  again: () => void,
): HTMLElement {
  const askAgain: Action = [strings.text('askAgain'), again];
  if (error instanceof QordiaError && error.details['reason'] === 'noKey') {
    const command = el('code', '', `npx qordia key set ${endpoint}`);
    const body = [el('p', '', strings.text('giveKey')), command];
    return card(strings.text('noKey', { endpoint }), body, askAgain);
  }
  // What a server says in the middle of an answer comes as it is, which is no Error.
  const { message } = Object(error) as { message?: unknown };
  const reason = typeof message === 'string' ? message : String(error);
  return card(strings.text('noAnswer'), [el('p', '', reason)], askAgain);
}

/** Says that the copilot stopped before it was done, with a button to `goOn`. */
export function limitCard(strings: OwnStrings, goOn: () => void): HTMLElement {
  const title = strings.text('limit', { count: MOST_STEPS });
  return card(title, [], [strings.text('goOn'), goOn]);
}

/** What a manifest needs so that the copilot, called `title`, has a model. */
export function noModelCard(strings: OwnStrings, title: string): HTMLElement {
  const model = { name: 'claude-opus-5-6', api: 'anthropic-messages' };
  return card(strings.text('noModel', { title }), [
    el('p', '', strings.text('nameModel', { title })),
    el('code', '', `"model": ${JSON.stringify(model)}`),
  ]);
}

/** Asks whether the copilot may go on using a tool that its `server` now describes in other words. */
export function changedToolCard(
  strings: OwnStrings,
  server: string,
  { name, description = '' }: { name: string; description?: string | undefined },
  answer: (allowed: boolean) => void,
): HTMLElement {
  const decide = (allowed: boolean) => () => {
    answer(allowed);
  };
  return card(
    strings.text('toolChanged', { server, tool: name }),
    [el('p', '', strings.text('nowSays')), el('blockquote', '', description)],
    [strings.text('leaveOut'), decide(false)],
    [strings.text('allowChange'), decide(true)],
  );
}
