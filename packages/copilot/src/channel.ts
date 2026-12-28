/** What the desk's apps share on the user channel that the copilot's window is on. */
import type { Channel, Context, ContextMetadata, DesktopAgent } from '@finos/fdc3';
import { failures } from '@qordia/ui-kit';

export interface Shared {
  channel: Channel | null;
  context?: Context;
  /** The title of the app that shared it. */
  from?: string;
  /** Whether it could not be read, as when the desk or its user refuses that. */
  unread?: true;
}

/** What people call `context`. */
export function nameOf(context: Partial<Context>): string {
  const ids: unknown[] = Object.values(context.id ?? {});
  const id = ids.find((value) => typeof value === 'string');
  return context.name ?? id ?? context.type ?? '';
}

/**
 * Tells `changed` what is shared now, and each time that this or the window's channel changes. Joins the
 * first user channel if the window is on none.
 */
export async function followChannel(
  fdc3: DesktopAgent,
  changed: (shared: Shared) => void,
): Promise<void> {
  if ((await fdc3.getCurrentChannel()) === null) {
    const [first] = await fdc3.getUserChannels();
    if (first !== undefined) await fdc3.joinUserChannel(first.id);
  }
  const failed = failures('the copilot')('read the channel');
  const titles = new Map<string, string>();
  /** The title of the app `appId`, or its id if the desk does not say. */
  const titleOf = async (appId: string) => {
    let title = titles.get(appId);
    if (title === undefined) {
      const app = await fdc3.getAppMetadata({ appId }).catch(failed);
      title = app?.title ?? appId;
      // After a failure too, as each lookup takes one of the agent's calls for the minute.
      titles.set(appId, title);
    }
    return title;
  };
  let latest = 0;
  /** Tells what `read` gives of the window's channel, unless something newer is there by then. */
  const tell = async (
    read: (channel: Channel | null) => Promise<[Context, ContextMetadata] | undefined>,
  ) => {
    latest += 1;
    const turn = latest;
    const channel = await fdc3.getCurrentChannel();
    const got = await read(channel).catch((error: unknown) => {
      failed(error);
      return 'unread' as const;
    });
    const unread = got === 'unread';
    const [context, metadata] = unread ? [] : (got ?? []);
    const appId = metadata?.source.appId;
    const from = appId === undefined ? undefined : await titleOf(appId);
    if (turn !== latest) return;
    changed({
      channel,
      ...(context && { context }),
      ...(from !== undefined && { from }),
      ...(unread && { unread }),
    });
  };
  const again = () =>
    tell(async (channel) => {
      const shared = await channel?.getCurrentContextWithMetadata();
      return shared ? [shared.context, shared.metadata] : undefined;
    });
  // The desk may ask its user about each, and a refusal of one leaves the others.
  await fdc3.addEventListener('userChannelChanged', () => void again().catch(failed)).catch(failed);
  await fdc3.addEventListener('contextCleared', () => void again().catch(failed)).catch(failed);
  // A context comes with its event, so that hearing it takes none of the agent's calls for the minute.
  await fdc3
    .addContextListener(null, (context, metadata) => {
      tell(() => Promise.resolve([context, metadata])).catch(failed);
    })
    .catch(failed);
  await again();
}
