/** An agent's entry in a desk's manifest, whether its program is an MCP client or the desk's own. */
import type { Desk } from './adding';
import { engine } from './engine';
import { titleOf } from './templates';

/** The desk's own tools that a new agent gets. */
const TOOLS = [
  'find_apps',
  'get_context',
  'list_windows',
  'share_context',
  'raise_intent',
  'open_app',
];

const READS_NOTHING =
  "None of the desk's apps says which contexts it shares, so the agent may read none. List them in " +
  'its interop.userChannels.listensFor, such as fdc3.instrument.';

/** An app of a desk's manifest, as far as an agent's entry follows from it. */
export interface App {
  appId?: unknown;
  type?: unknown;
  details?: { url?: unknown };
  agent?: { endpoints?: string[] };
  interop?: {
    userChannels?: Contexts;
    appChannels?: ({ id: string } & Contexts)[];
    intents?: { listensFor?: Record<string, { agent?: unknown }> };
  };
}

interface Contexts {
  broadcasts?: string[];
  listensFor?: string[];
}

/** An agent's entry in the manifest's `apps`. */
type AgentEntry = Awaited<ReturnType<typeof agentEntry>>;

/**
 * The entry of the agent `name` in the manifest, beside `apps`: it may read the contexts that they
 * share, and use every intent that they mark for agents. Its program is outside the desk.
 */
export async function agentEntry(name: string, apps: App[]) {
  const { intentTool } = await engine();
  const intents = apps.flatMap(({ appId, interop }) =>
    Object.entries(interop?.intents?.listensFor ?? {})
      .filter(([, handler]) => handler.agent !== undefined)
      // The check of the desk reports an app whose id is not one.
      .flatMap(([intent]) => intentTool(String(appId), intent) ?? []),
  );
  const user = apps.flatMap(({ interop }) => interop?.userChannels ?? []);
  const own = apps.flatMap(({ interop }) => interop?.appChannels ?? []);
  const ids = [...new Set(own.map(({ id }) => id))];
  return {
    appId: name,
    title: titleOf(name),
    type: 'other',
    details: {},
    permissions: ['windows.manage', 'apps.launch'],
    interop: {
      userChannels: { listensFor: typesOf(user) },
      ...(ids.length > 0 && {
        appChannels: ids.map((id) => ({
          id,
          listensFor: typesOf(own.filter((channel) => channel.id === id)),
        })),
      }),
    },
    agent: { tools: [...TOOLS, ...intents] },
  };
}

/** A note if the agent of `entry` may read no contexts, as no app says which it shares. */
export function readsNothing({ interop }: AgentEntry): string[] {
  return interop.userChannels.listensFor.length === 0 ? [READS_NOTHING] : [];
}

/** The types of the contexts that apps share on `channels`. */
function typesOf(channels: Contexts[]): string[] {
  const shared = channels.flatMap(({ broadcasts = [], listensFor = [] }) => [
    ...broadcasts,
    ...listensFor,
  ]);
  return [...new Set(shared)];
}

export function appsOf(desk: Desk): App[] {
  return Array.isArray(desk.apps) ? (desk.apps as App[]) : [];
}
