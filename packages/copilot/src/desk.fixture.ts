/** A desk with a blotter that shares an instrument, a chart, and the copilot. */
import type { GatewayEndpoint } from '@qordia/platform';
import { type Approval, type DeskOptions, type TestApp, createDesk } from '@qordia/testing';

import { Chat, type Happening } from './chat';
import { hasModel } from './model';
import { settings } from './setting';

export const AAPL = { type: 'fdc3.instrument', id: { ticker: 'AAPL' }, name: 'Apple' };
export const MSFT = { type: 'fdc3.instrument', id: { ticker: 'MSFT' }, name: 'Microsoft' };

const shares = { userChannels: { broadcasts: [AAPL.type], listensFor: [AAPL.type] } };
const page = { type: 'web' as const, details: { url: 'index.html' }, interop: shares };
const TOOLS = ['find_apps', 'get_context', 'list_windows', 'share_context', 'open_app'];

type Manifest = Parameters<typeof createDesk>[0];
type Model = NonNullable<GatewayEndpoint['model']>;

/** Opens the chart with what the blotter shares, as a scripted model asks for it. */
export const OPEN = { name: 'open_app', input: { appId: 'chart', context: AAPL } };

/**
 * How long a test has whose answer takes the most steps, in ms. The test desk answers on its tick, so
 * that takes over 4 s on a fast computer, of the 5 s that a test has by default.
 */
export const LONG_ANSWER = 20_000;

const CLAUDE: Model = { name: 'claude-opus-5-6', api: 'anthropic-messages' };

/** A desk whose copilot asks `model`. */
export function manifest(model = CLAUDE): Manifest {
  const url = 'https://api.anthropic.com/v1/';
  const endpoint = { id: 'model', kind: 'model' as const, url, auth: { type: 'none' as const } };
  return {
    platform: { id: 'acme', name: 'Acme' },
    agents: { endpoints: [{ ...endpoint, model }] },
    apps: [
      { appId: 'blotter', title: 'Blotter', ...page },
      { appId: 'chart', title: 'Chart', ...page },
      {
        appId: 'copilot',
        title: 'Copilot',
        ...page,
        permissions: ['windows.manage', 'apps.launch'],
        agent: { endpoints: ['model'], tools: [...TOOLS] },
      },
    ],
  };
}

/**
 * The desk of `manifest`, whose blotter shares AAPL on the channel that the copilot is on too, and whose
 * other apps listen for instruments once they open.
 */
export async function openDesk(desk: Manifest, options: DeskOptions) {
  const onLaunch: DeskOptions['onLaunch'] = async (_, { fdc3 }) => {
    await fdc3.addContextListener(AAPL.type, () => undefined);
  };
  const opened = await createDesk(desk, { onLaunch, ...options });
  const blotter = await opened.connect('blotter');
  await blotter.fdc3.joinUserChannel('fdc3.channel.1');
  await blotter.fdc3.broadcast(AAPL);
  const copilot = await opened.connect('copilot');
  await copilot.fdc3.joinUserChannel('fdc3.channel.1');
  return { blotter, copilot };
}

/** Allows everything, and keeps what it was asked in `asked`. */
export function allowing(asked: Approval[] = []) {
  return (approval: Approval) => {
    asked.push(approval);
    return 'allowOnce' as const;
  };
}

/** A chat of `copilot`, whose user lets it see the channel while `seen` says so. */
export async function chatOf(copilot: TestApp, seen = () => true): Promise<Chat> {
  const endpoints = await copilot.gateway.endpoints();
  const endpoint = endpoints.find(hasModel);
  if (endpoint === undefined) throw new Error('the desk names no model');
  const asks = { seen, approve: () => Promise.resolve(true), away: () => undefined };
  return new Chat(settings(copilot, 'Copilot', endpoint, endpoints, asks));
}

/** Everything that happens. */
export async function all(happening: AsyncIterable<Happening>): Promise<Happening[]> {
  const happened: Happening[] = [];
  for await (const it of happening) happened.push(it);
  return happened;
}
