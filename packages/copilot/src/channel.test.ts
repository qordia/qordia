import { expect, it, vi } from 'vitest';

import { type Shared, followChannel } from './channel';
import { AAPL, MSFT, manifest, openDesk } from './desk.fixture';

/** What the copilot of a desk is told of its channel, once `changes` has changed the desk. */
async function told(changes: (desk: Awaited<ReturnType<typeof openDesk>>) => void) {
  vi.spyOn(console, 'error').mockImplementation(() => undefined);
  const desk = await openDesk(manifest(), {});
  changes(desk);
  const shared: Shared[] = [];
  await followChannel(desk.copilot.fdc3, (now) => shared.push(now));
  return { ...desk, shared };
}

it('asks once for the title of an app, also when the desk refuses it', async () => {
  const lookUp = vi.fn().mockRejectedValue(new Error('not for agents'));
  const { blotter, shared } = await told(({ copilot: { fdc3 } }) => {
    vi.spyOn(fdc3, 'getAppMetadata').mockImplementation(lookUp);
  });
  for (const context of [MSFT, AAPL, MSFT]) await blotter.fdc3.broadcast(context);
  await vi.waitFor(() => {
    expect(shared.at(-1)).toMatchObject({ context: MSFT, from: 'blotter' });
  });
  expect(lookUp).toHaveBeenCalledTimes(1);
});

it('says so if the user lets it neither read the channel nor listen to it', async () => {
  const refused = new Error('the user said no');
  const { copilot, shared } = await told(({ copilot: { fdc3 } }) => {
    vi.spyOn(fdc3, 'addContextListener').mockRejectedValue(refused);
    const getCurrentChannel = fdc3.getCurrentChannel.bind(fdc3);
    vi.spyOn(fdc3, 'getCurrentChannel').mockImplementation(async () => {
      const channel = await getCurrentChannel();
      if (channel === null) return null;
      const getCurrentContextWithMetadata = () => Promise.reject(refused);
      return { ...channel, getCurrentContextWithMetadata };
    });
  });
  expect(shared).toMatchObject([{ channel: { id: 'fdc3.channel.1' }, unread: true }]);

  // It still hears that the window went elsewhere.
  await copilot.fdc3.leaveCurrentChannel();
  await vi.waitFor(() => {
    expect(shared.at(-1)).toEqual({ channel: null });
  });
});
