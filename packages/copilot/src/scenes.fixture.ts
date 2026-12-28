/** The copilot's window in the states it has, on a test desk, for `pnpm test:accessibility`. */
import { type ModelTurn, scriptedModel } from '@qordia/testing';

import { startCopilot } from './copilot';
import { OPEN, manifest, openDesk } from './desk.fixture';
import { answered, ask, press, says, until } from './page.fixture';

const ANSWER = `Chart shows **AAPL**, which Blotter shares.

| App | Open |
|---|---|
| Chart | yes |
| Blotter | yes |

- \`share_context\` puts another instrument on the channel.`;
const ANSWERS: ModelTurn[] = [{ calls: [OPEN] }, { text: ANSWER }];

/** What each state asks, and what its model answers. */
const SCENES: Record<string, { turns: ModelTurn[]; asks?: string; denies?: true; then?: string }> =
  {
    start: { turns: [] },
    waiting: { turns: ANSWERS, asks: 'Open a chart for this' },
    answered: { turns: ANSWERS, asks: 'Open a chart for this' },
    refused: {
      turns: [{ calls: [OPEN] }, { text: 'I left it as it is.' }],
      asks: 'Open a chart for this',
      denies: true,
    },
    failed: { turns: [], asks: 'What is open on my desk?' },
    chats: { turns: [{ text: 'Blotter is.' }], asks: 'What is open on my desk?', then: 'Chats' },
  };

/** Shows the state that the page's URL names, such as `?scene=start&mode=dark`. */
async function show(search: URLSearchParams): Promise<void> {
  const name = search.get('scene') ?? '';
  const scene = SCENES[name];
  if (scene === undefined) throw new Error(`there is no scene ${name}`);
  const { turns, asks, denies, then } = scene;
  await wear(search.get('mode') ?? '');
  const { copilot } = await openDesk(manifest(), {
    endpoints: scriptedModel(turns),
    approve: () => {
      if (name === 'waiting') return new Promise(() => undefined);
      return denies === true ? 'deny' : 'allowOnce';
    },
  });
  await startCopilot(copilot);
  if (asks !== undefined) ask(asks);
  if (name === 'waiting') await until(() => says('.steps .waits').endsWith('Chart'));
  else await answered();
  if (then !== undefined) press(then);
}

/** Sets the theme's variables for `mode`, as the desk does in each window. */
async function wear(mode: string): Promise<void> {
  const modes = (await (await fetch('/theme.json')).json()) as Record<string, object>;
  const { style } = document.documentElement;
  for (const [name, value] of Object.entries(modes[mode] ?? {})) {
    style.setProperty(name, String(value));
  }
  style.colorScheme = mode === 'high-contrast' ? '' : mode;
}

// The check waits for as long as the page says that it is busy.
document.body.ariaBusy = 'true';
show(new URLSearchParams(location.search))
  .catch((error: unknown) => {
    document.body.textContent = `The preview failed: ${String(error)}`;
  })
  .finally(() => {
    document.body.ariaBusy = null;
  });
