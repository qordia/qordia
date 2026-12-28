import { expect, it } from 'vitest';

import { unfinished } from './unfinished';

it('keeps text and uses of tools in their order, and what a model takes back', () => {
  const messages = unfinished([
    { type: 'text', text: 'Let me ' },
    { type: 'text', text: 'look.' },
    { type: 'use', use: { id: '1', tool: 'open_app', input: 'no JSON' } },
    { type: 'answer', id: '1', answer: { text: 'not so', failed: true } },
    { type: 'text', text: ' ' },
  ]);
  const use = { toolCallId: '1', toolName: 'open_app' };
  const output = { type: 'error-text', value: 'not so' };
  expect(messages).toEqual([
    {
      role: 'assistant',
      content: [
        { type: 'text', text: 'Let me look.' },
        { type: 'tool-call', ...use, input: {} },
      ],
    },
    { role: 'tool', content: [{ type: 'tool-result', ...use, output }] },
  ]);
});

it('keeps nothing of a step that said nothing', () => {
  expect(unfinished([{ type: 'text', text: '\n' }])).toEqual([]);
});
