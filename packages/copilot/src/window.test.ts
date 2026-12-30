// @vitest-environment happy-dom
import { type DeskOptions, type ModelTurn, scriptedModel } from '@qordia/testing';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { MOST_STEPS } from './chat';
import { startCopilot } from './copilot';
import { LONG_ANSWER, MSFT, OPEN, allowing, manifest, openDesk } from './desk.fixture';
import { all, answered, ask, press, says, texts } from './page.fixture';

/** The copilot's window on a desk whose model gives `turns`. */
async function opened(turns: ModelTurn[] = [], options: DeskOptions = {}, desk = manifest()) {
  const model = scriptedModel(turns);
  const apps = await openDesk(desk, {
    endpoints: model,
    approve: allowing(),
    ...options,
  });
  await startCopilot(apps.copilot);
  return { ...apps, model };
}

beforeEach(() => {
  document.body.replaceChildren();
  document.adoptedStyleSheets = [];
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
});

describe('the start', () => {
  it('says what is shared, by whom, and what to ask about it', async () => {
    const { blotter } = await opened();
    expect(document.title).toBe('Copilot');
    expect(says('.bar')).toContain('claude-opus-5-6');
    expect(says('.strip')).toContain('Apple, shared by Blotter');
    expect(texts('.start button')).toContain('Open an app that shows Apple');

    await blotter.fdc3.broadcast(MSFT);
    await vi.waitFor(() => {
      expect(says('.strip')).toContain('Microsoft, shared by Blotter');
    });
    expect(texts('.start button')).toContain('Which apps can show Microsoft?');
  });

  it('follows the window to another channel', async () => {
    const { copilot } = await opened();
    await copilot.fdc3.joinUserChannel('fdc3.channel.2');
    await vi.waitFor(() => {
      expect(says('.strip')).toContain('Nothing is shared on this channel');
    });
    expect(texts('.start button')).toEqual(['What is open on my desk?', 'What can my apps do?']);
    await copilot.fdc3.leaveCurrentChannel();
    await vi.waitFor(() => {
      expect(says('.strip')).toContain('On no channel');
    });
  });

  it('names an app by its id if the desk does not tell its title', async () => {
    const { copilot } = await openDesk(manifest(), {});
    vi.spyOn(copilot.fdc3, 'getAppMetadata').mockRejectedValue(new Error('not now'));
    await startCopilot(copilot);
    expect(says('.strip')).toContain('Apple, shared by blotter');
  });

  it('says what the manifest lacks if it names no model', async () => {
    const desk = manifest();
    delete desk.agents?.endpoints?.[0]?.model;
    await opened([], {}, desk);
    expect(says()).toContain('The desk names no model for Copilot');
    expect(says('code')).toContain('"api":"anthropic-messages"');
    expect(document.querySelector('textarea')).toBeNull();
  });

  it('has no strip if the copilot may not read what is shared', async () => {
    const desk = manifest();
    const [, , copilot] = desk.apps;
    if (copilot?.agent) copilot.agent.tools = ['find_apps'];
    await opened([], {}, desk);
    expect(document.querySelector('.strip')).toBeNull();
    expect(says('.start')).toContain('What is open on my desk?');
  });
});

describe('a question', () => {
  it('is answered, with each step that it took', async () => {
    await opened([{ calls: [OPEN] }, { text: 'Chart shows **AAPL**.' }]);
    ask('open a chart for this');
    expect(says('.composer button')).toBe('Stop');
    await answered();

    expect(texts('.question')).toEqual(['open a chart for this']);
    expect(texts('.steps summary')).toEqual([
      'Looked at the desk’s apps',
      'Read Apple from Blotter',
      'Opened Chart with Apple',
    ]);
    expect(says('.steps li:last-child pre')).toContain('"appId": "chart"');
    expect(says('.answer strong')).toBe('AAPL');
    expect(says('[role=status]')).toBe('Chart shows AAPL.');
    expect(document.activeElement?.tagName).toBe('TEXTAREA');
  });

  it('waits for the user where the desk asks them, and can be stopped then', async () => {
    const approve = vi.fn(() => new Promise<never>(() => undefined));
    await opened([{ calls: [OPEN] }], { approve });
    ask('open a chart');
    await vi.waitFor(() => {
      expect(approve).toHaveBeenCalled();
    });
    expect(texts('.steps .waits')).toEqual(['Waiting to open Chart']);
    expect(says('.steps li:last-child')).toContain('it does so in a window of its own');

    press('Stop');
    await answered();
    expect(texts('.steps .gone')).toEqual(['Stopped waiting to open Chart']);
    expect(says()).toContain('Stopped.');
  });

  it('shows what the user did not allow', async () => {
    await opened([{ calls: [OPEN] }, { text: 'I left it.' }], { approve: () => 'deny' });
    press('What is open on my desk?');
    expect(document.activeElement?.tagName).toBe('TEXTAREA');
    await answered();
    expect(texts('.steps .failed')).toEqual(['Did not open Chart']);
  });

  it('stops the copilot from seeing the channel once they turn that off', async () => {
    await opened([{ text: 'Which one?' }]);
    document.querySelector<HTMLInputElement>('.strip input')?.click();
    ask('open a chart for this');
    await answered();
    expect(texts('.steps summary')).toEqual([
      'Looked at the desk’s apps',
      'Did not read what is shared',
    ]);
  });
});

it('stays at the end of the chat while the reader is there', async () => {
  const approve = vi.fn(() => new Promise<never>(() => undefined));
  await opened([{ text: 'Well.', calls: [OPEN] }], { approve });
  const main = document.querySelector('main');
  // The page has no layout here, so each character is as high as a line.
  Object.defineProperty(main, 'scrollHeight', { get: () => says().length * 20 });
  ask('open a chart');
  await vi.waitFor(() => {
    expect(approve).toHaveBeenCalled();
  });
  expect(says()).toContain('Waiting to open Chart');
  expect(main?.scrollTop).toBe(main?.scrollHeight);
});

describe('a question without an answer', () => {
  it('that failed can be asked again, and goes on from there', async () => {
    const { model } = await opened([{ calls: [OPEN] }]);
    ask('open a chart');
    await answered();
    expect(says('.card')).toContain('The model did not answer');
    press('Ask again');
    await answered();
    expect(all('.card')).toHaveLength(1);
    expect(texts('.question')).toEqual(['open a chart']);
    expect(model.requests).toHaveLength(3);

    ask('open two');
    expect(all('.card')).toHaveLength(0);
    await answered();
    expect(all('.card')).toHaveLength(1);
  });

  it('that fails in the middle says why, and is answered anew', async () => {
    const asked: string[] = [];
    const delta = { choices: [{ index: 0, delta: { role: 'assistant', content: 'Well' } }] };
    const error = { error: { message: 'the model runner has stopped' } };
    const body = [delta, error].map((it) => `data: ${JSON.stringify(it)}\n\n`).join('');
    const headers = { 'content-type': 'text/event-stream' };
    const endpoints = async (request: Request) => {
      asked.push(await request.text());
      return new Response(body, { headers });
    };
    const local = { name: 'qwen3:8b', api: 'openai-chat-completions' as const };
    await opened([], { endpoints }, manifest(local));
    ask('why?');
    await answered();
    expect(says('.card')).toContain('the model runner has stopped');
    press('Ask again');
    await answered();
    expect(asked[1]).toBe(asked[0]);
  });
});

describe('an answer that ends early', () => {
  it.each([
    ['max_tokens', 'The answer stops here'],
    ['refusal', 'provider kept the rest'],
  ])('says why, when the model stops for %s', async (reason, why) => {
    const { copilot } = await opened();
    const said = { type: 'text_delta', text: 'Well' };
    const events = [
      { type: 'message_start', message: { id: '1', model: 'm', usage: { input_tokens: 1 } } },
      { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
      { type: 'content_block_delta', index: 0, delta: said },
      { type: 'content_block_stop', index: 0 },
      { type: 'message_delta', delta: { stop_reason: reason }, usage: { output_tokens: 1 } },
      { type: 'message_stop' },
    ];
    const body = events.map((event) => `data: ${JSON.stringify(event)}\n\n`).join('');
    const headers = { 'content-type': 'text/event-stream' };
    const fetch = () => Promise.resolve(new Response(body, { headers }));
    await startCopilot({ ...copilot, gateway: { ...copilot.gateway, fetch } });
    ask('why?');
    await answered();
    expect(says('.answer')).toBe('Well');
    expect(says('.conversation > .muted')).toContain(why);
  });

  it('after too many steps goes on if they say so', { timeout: LONG_ANSWER }, async () => {
    const turns = Array.from({ length: MOST_STEPS }, () => ({ calls: [{ name: 'list_windows' }] }));
    await opened([...turns, { text: 'Two windows.' }]);
    ask('what is open?');
    await answered();
    expect(says('.card')).toContain('I stopped after 12 steps');
    press('Go on');
    await answered();
    expect(says('.answer')).toBe('Two windows.');
  });
});

describe('the chats', () => {
  it('are kept, opened, gone on with and deleted', async () => {
    const { model } = await opened([{ text: 'One.' }, { text: 'Two.' }, { text: 'Three.' }]);
    ask('first');
    await answered();
    press('New chat');
    expect(texts('.question')).toEqual([]);
    ask('second');
    await answered();

    press('Chats');
    await vi.waitFor(() => {
      expect(all('.kept li')).toHaveLength(2);
    });
    expect(says('.kept')).toMatch(/second.*first/);
    (all('.kept .q-flat')[1] as HTMLButtonElement).click();
    await vi.waitFor(() => {
      expect(texts('.question')).toEqual(['first']);
    });
    expect(texts('.answer')).toEqual(['One.']);
    ask('more');
    await answered();
    expect(JSON.stringify(model.requests[2])).toMatch(/first.*One\..*more/);

    press('Chats');
    await vi.waitFor(() => {
      expect(says('.kept')).toMatch(/first.*second/);
    });
    press('Delete “second”');
    await vi.waitFor(() => {
      expect(all('.kept li')).toHaveLength(1);
    });
    press('Delete all chats');
    press('Press again to delete it');
    await vi.waitFor(() => {
      expect(says()).toBe('The chats that you have are kept here.');
    });
    press('Back');
    expect(says('.start')).toContain('What should I do on your desk?');
  });
});

describe('a list of chats that comes late', () => {
  /** The copilot, whose desk gives its state once `release` says so, after the first chat is kept. */
  async function slow() {
    const model = scriptedModel([{ text: 'One.' }, { text: 'Two.' }]);
    const { copilot } = await openDesk(manifest(), { endpoints: model });
    const { state } = copilot;
    let held = Promise.resolve();
    const get = async (key: string) => {
      await held;
      return state.get(key);
    };
    await startCopilot({ ...copilot, state: { ...state, get } });
    ask('first');
    await answered();
    let release: () => void = () => undefined;
    const hold = () => {
      held = new Promise((resolve) => {
        release = resolve;
      });
    };
    return {
      hold,
      release: () => {
        release();
      },
    };
  }

  it('does not take the place of a question asked since', async () => {
    const { hold, release } = await slow();
    hold();
    press('Chats');
    ask('second');
    await answered();
    release();
    await new Promise((next) => setTimeout(next, 50));
    expect(texts('.question')).toEqual(['first', 'second']);
    expect(texts('.answer')).toEqual(['One.', 'Two.']);
  });

  it('nor does a chat opened from it', async () => {
    const { hold, release } = await slow();
    press('New chat');
    press('Chats');
    await vi.waitFor(() => {
      expect(all('.kept li')).toHaveLength(1);
    });
    hold();
    (all('.kept .q-flat')[0] as HTMLButtonElement).click();
    press('Back');
    ask('second');
    await answered();
    release();
    await new Promise((next) => setTimeout(next, 50));
    expect(texts('.question')).toEqual(['second']);
  });
});
