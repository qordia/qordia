import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';

import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { checkNode, download } from './fetch';

describe('the Node.js a download needs', () => {
  it('is one whose HTTPS goes through the proxy and trusts the system', () => {
    for (const good of ['22.21.0', '22.24.0', '24.5.0', '25.0.0']) {
      expect(() => {
        checkNode(good);
      }, good).not.toThrow();
    }
    for (const bad of ['22.20.1', '23.11.0', '24.4.9', '20.19.0']) {
      expect(() => {
        checkNode(bad);
      }, bad).toThrow(/needs Node.js 22.21 or later, or 24.5 or later/);
    }
  });
});

describe('a download from this computer', () => {
  let server: Server;
  let base: string;
  beforeAll(async () => {
    server = createServer((request, response) => {
      const routes: Record<string, () => void> = {
        '/ten': () => response.end('0123456789'),
        '/moved': () => response.writeHead(302, { location: '/ten' }).end(),
        '/away': () => response.writeHead(302, { location: 'http://example.com/' }).end(),
        '/loop': () => response.writeHead(302, { location: '/loop' }).end(),
      };
      (routes[request.url ?? ''] ?? (() => response.writeHead(404).end()))();
    });
    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
    base = `http://127.0.0.1:${String((server.address() as AddressInfo).port)}`;
  });
  afterAll(() => {
    server.close();
  });

  it('follows redirects on this computer, and stops at its most bytes', async () => {
    expect((await download(new URL(`${base}/moved`), 10)).toString()).toBe('0123456789');
    await expect(download(new URL(`${base}/ten`), 9)).rejects.toThrow(/over 9 bytes/);
    await expect(download(new URL(`${base}/nothing`), 9)).rejects.toThrow(/answered 404/);
    await expect(download(new URL(`${base}/loop`), 9)).rejects.toThrow(/redirected more than 5/);
  });

  it('goes over HTTP only on this computer', async () => {
    await expect(download(new URL(`${base}/away`), 9)).rejects.toThrow(
      /not HTTPS, nor HTTP on this computer/,
    );
  });
});
