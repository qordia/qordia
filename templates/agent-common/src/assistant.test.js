// Runs the agent on the real runtime, compiled to WebAssembly, with a model whose replies are written
// here. Its entry in the desk's qordia.json says what it may do, so the tests fail once that no longer
// lets it do what it needs to.
import { readFileSync } from 'node:fs';

import { createDesk, scriptedModel } from '@qordia/testing';
import { expect, it } from 'vitest';

import { startChat } from './assistant.js';

const ours = JSON.parse(readFileSync(new URL('../../../{{manifest}}', import.meta.url), 'utf8'));
/** An app for the agent to use, whatever apps the desk has. */
const viewer = {
  appId: 'test-viewer',
  title: 'Viewer',
  type: 'web',
  details: { url: 'viewer/index.html' },
  interop: { userChannels: { listensFor: ['fdc3.instrument'] } },
};
const manifest = { ...ours, apps: [...ours.apps, viewer] };

const MSFT = { type: 'fdc3.instrument', id: { ticker: 'MSFT' } };
const SHOWS_MSFT = [
  { calls: [{ name: 'open_app', input: { appId: 'test-viewer' } }] },
  { calls: [{ name: 'share_context', input: { context: MSFT } }] },
  { text: 'Here is MSFT.' },
];

/** What the agent answers to `question`, whose user answers each approval with `approval`. */
async function answerTo(question, approval, model) {
  const asked = [];
  const shown = [];
  let joined = false;
  const desk = await createDesk(manifest, {
    endpoints: model,
    approve: ({ wants }) => {
      // An agent that runs outside the desk is let in first.
      if (!joined) return 'allowOnce';
      asked.push(wants);
      return approval;
    },
    onLaunch: async (_, { fdc3 }) => {
      const [first] = await fdc3.getUserChannels();
      await fdc3.joinUserChannel(first.id);
      await fdc3.addContextListener('fdc3.instrument', ({ id }) => shown.push(id.ticker));
    },
  });
  const ask = await startChat(await desk.connect('{{name}}'));
  joined = true;
  let said = '';
  for await (const part of ask(question)) said += part.text ?? '';
  return { asked, shown, said };
}

it('opens an app and shows what the user asked for in it, once they approve', async () => {
  const model = scriptedModel(SHOWS_MSFT);
  const { asked, shown, said } = await answerTo('Show me MSFT', 'allowOnce', model);
  expect(asked).toHaveLength(2);
  expect(shown).toEqual(['MSFT']);
  expect(said).toBe('Here is MSFT.');
});

it('tells the model what the user refused', async () => {
  const model = scriptedModel([SHOWS_MSFT[0], { text: 'I left it closed.' }]);
  const { shown, said } = await answerTo('Show me MSFT', 'deny', model);
  expect(shown).toEqual([]);
  expect(JSON.stringify(model.requests.at(-1))).toContain('permission_denied');
  expect(said).toBe('I left it closed.');
});
