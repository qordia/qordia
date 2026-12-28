import { expect, it } from 'vitest';

import { lineOf } from './steps';
import { ownStrings } from './strings';

const context = { type: 'fdc3.instrument', id: { ticker: 'AAPL' } };
const labelled = (data: object) => JSON.stringify({ from: 'the desk', data });

it.each([
  [labelled({ context, metadata: { source: { appId: 'blotter' } } }), 'Read AAPL from blotter'],
  [labelled({ context: null }), 'Saw that nothing is shared'],
  // The start of a long answer, as a chat from before has it.
  [`${labelled({ context }).slice(0, 40)}…`, 'Read what is shared'],
])('tells what was read of the channel in %s', (text, line) => {
  const use = { id: '1', tool: 'get_context', input: {} };
  expect(lineOf(ownStrings(['en']), new Map(), use, { text, failed: false })).toBe(line);
});
