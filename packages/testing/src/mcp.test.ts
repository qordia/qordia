import { expect, it } from 'vitest';

import { createDesk } from './index';
import { mcpClientOf } from './mcp';
import { withNotes } from './notes.fixture';

it('is a client of the desk as an MCP client outside it is one', async () => {
  const desk = await createDesk(withNotes, { approve: () => 'allowOnce' });
  const client = await mcpClientOf(await desk.connect('assistant'));

  expect(client.getServerVersion()?.name).toBe('qordia-desk');
  const opened = await client.callTool({ name: 'open_app', arguments: { appId: 'chart' } });
  expect(opened.structuredContent).toMatchObject({ appIdentifier: { appId: 'chart' } });
  await client.close();
});
