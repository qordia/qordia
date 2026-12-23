import type { PlatformManifest } from '@qordia/protocol';
import { describe, expect, it } from 'vitest';

import { type TestApp, type TestDesk, createDesk } from './index';
import { instrument, manifest } from './manifest.fixture';

const price = { type: 'fdc3.valuation', value: 412 };

/** The test desk, with `prices`, whose intent is a tool, and an agent, `assistant`. */
const withAgent: PlatformManifest = {
  ...manifest,
  apps: [
    ...manifest.apps,
    {
      appId: 'prices',
      title: 'Prices',
      type: 'web',
      details: { url: 'prices/index.html' },
      interop: {
        intents: {
          listensFor: {
            GetPrice: {
              contexts: ['fdc3.instrument'],
              agent: { description: 'The latest price of an instrument.', risk: 'read' },
            },
          },
        },
      },
    },
    {
      appId: 'assistant',
      title: 'Assistant',
      type: 'web',
      details: { url: 'assistant/index.html' },
      interop: { userChannels: { listensFor: ['fdc3.instrument'] } },
      agent: { tools: ['get_context', 'raise_intent', 'prices__GetPrice'] },
    },
  ],
};

async function joined(): Promise<{ desk: TestDesk; assistant: TestApp }> {
  const desk = await createDesk(withAgent);
  return { desk, assistant: await desk.connect('assistant') };
}

describe('agent', () => {
  it('lists the tools it may use now, with what each takes', async () => {
    const { assistant } = await joined();

    const tools = await assistant.agent.tools();

    expect(tools.map(({ name, risk }) => [name, risk])).toEqual([
      ['get_context', 'read'],
      ['prices__GetPrice', 'read'],
    ]);
    expect(tools[1]?.inputSchema).toMatchObject({ type: 'object', required: ['context'] });
  });

  it('reads the context of the channel it is on, and an intent of a running app', async () => {
    const { desk, assistant } = await joined();
    const blotter = await desk.connect('blotter');
    const prices = await desk.connect('prices');
    await prices.fdc3.addIntentListener('GetPrice', () => Promise.resolve(price));
    await blotter.fdc3.joinUserChannel('fdc3.channel.1');
    await blotter.fdc3.broadcast(instrument('MSFT'));
    await assistant.fdc3.joinUserChannel('fdc3.channel.1');

    expect(await assistant.agent.call('get_context')).toMatchObject({
      context: instrument('MSFT'),
      metadata: { source: { appId: 'blotter' } },
    });
    const context = instrument('MSFT');
    expect(await assistant.agent.call('prices__GetPrice', { context })).toMatchObject({
      context: price,
      metadata: { source: { appId: 'prices' } },
    });
  });

  it('may change nothing on the desk yet, on any path', async () => {
    const { desk, assistant } = await joined();
    const blotter = await desk.connect('blotter');
    await assistant.fdc3.joinUserChannel('fdc3.channel.1');

    const context = instrument('MSFT');
    await expect(
      assistant.agent.call('raise_intent', { intent: 'ViewChart', context }),
    ).rejects.toMatchObject({ code: 'permission_denied', details: { reason: 'needsApproval' } });
    await expect(assistant.fdc3.raiseIntent('ViewChart', context)).rejects.toThrow();
    await expect(assistant.fdc3.broadcast(context)).rejects.toThrow('AccessDenied');
    await expect(blotter.agent.tools()).rejects.toMatchObject({ code: 'permission_denied' });
  });
});
