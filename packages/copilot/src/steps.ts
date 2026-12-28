/** What each use of a tool says to people. */
import { nameOf } from './channel';
import type { Use } from './chat';
import { el } from './dom';
import type { Answer } from './readings';
import type { OwnStrings } from './strings';

/** How a use of a tool stands: `gone` if the user stopped the copilot before its answer. */
export type State = 'waits' | 'gone' | Answer;

/** The titles of the desk's apps, by id, as the tools' answers give them. */
export type Titles = Map<string, string>;

/** A step of an answer: `line`, which says what it does, over what the tool got and answered. */
export function drawStep(line: string, { tool, input }: Use, state: State): HTMLDetailsElement {
  const answer = typeof state === 'string' ? {} : { answer: parsed(state.text) };
  const detail = el('pre', '', JSON.stringify({ tool, input, ...answer }, null, 2));
  detail.tabIndex = 0;
  return el('details', '', el('summary', kindOf(state), line), detail);
}

function kindOf(state: State): string {
  if (typeof state === 'string') return state;
  return state.failed ? 'failed' : '';
}

/** What `use` does, as it stands. */
export function lineOf(strings: OwnStrings, titles: Titles, use: Use, state: State): string {
  const { will, did } = said(strings, titles, use, state);
  if (state === 'waits') return strings.text('waitsTo', { what: will });
  if (state === 'gone') return strings.text('gaveUp', { what: will });
  return state.failed ? strings.text('didNot', { what: will }) : did;
}

function said(strings: OwnStrings, titles: Titles, { tool, input }: Use, state: State) {
  const given = record(input);
  const context = record(given['context']);
  const what = nameOf(context);
  switch (tool) {
    case 'find_apps':
      return { will: strings.text('toFindApps'), did: strings.text('foundApps') };
    case 'list_windows':
      return { will: strings.text('toListWindows'), did: strings.text('listedWindows') };
    case 'get_context':
      return { will: strings.text('toRead'), did: readOf(strings, titles, state) };
    case 'share_context':
      return { will: strings.text('toShare', { what }), did: strings.text('shared', { what }) };
    case 'raise_intent': {
      const intent = String(given['intent']);
      return { will: strings.text('toRaise', { intent }), did: strings.text('raised', { intent }) };
    }
    case 'open_app': {
      const app = titleOf(titles, given['appId']);
      const did = strings.text(what === '' ? 'opened' : 'openedWith', { app, what });
      return { will: strings.text('toOpen', { app }), did };
    }
    default:
      return { will: strings.text('toUse', { tool }), did: strings.text('used', { tool }) };
  }
}

/** What was read of the channel. */
function readOf(strings: OwnStrings, titles: Titles, state: State): string {
  if (typeof state === 'string') return '';
  // A chat from before has only the start of a long answer.
  if (typeof parsed(state.text) === 'string') return strings.text('readShared');
  const data = dataOf(state);
  const what = nameOf(record(data['context']));
  if (what === '') return strings.text('readNothing');
  const { appId } = record(record(data['metadata'])['source']);
  return strings.text('read', { what, app: titleOf(titles, appId) });
}

/** Adds to `titles` those of the apps that `answer` of `find_apps` lists. */
export function learnTitles(titles: Titles, answer: Answer): void {
  const { apps } = dataOf(answer);
  for (const app of Array.isArray(apps) ? apps : []) {
    const { appId, title } = record(app);
    if (typeof appId === 'string' && typeof title === 'string') titles.set(appId, title);
  }
}

const titleOf = (titles: Titles, appId: unknown) => titles.get(String(appId)) ?? String(appId);

/** What a labelled answer holds. */
const dataOf = ({ text }: Answer) => record(record(parsed(text))['data']);

/** `value` as an object, empty if it is none: a model or an app wrote it. */
function record(value: unknown): Record<string, unknown> {
  return typeof value === 'object' && value !== null ? (value as Record<string, unknown>) : {};
}

function parsed(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return text;
  }
}
