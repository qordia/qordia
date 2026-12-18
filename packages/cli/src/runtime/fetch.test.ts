import { writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { newFolders } from '../desk.fixture';
import { checkNode, download } from './fetch';

const newFolder = newFolders('fetch');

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
        // With no length said, as a stream.
        '/chunked': () => {
          response.write('01234');
          response.end('56789');
        },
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
    await expect(download(new URL(`${base}/chunked`), 9)).rejects.toThrow(/over 9 bytes/);
    expect((await download(new URL(`${base}/chunked`), 10)).toString()).toBe('0123456789');
  });

  it('reads a file, and stops at its most bytes', async () => {
    const file = join(newFolder(), 'ten');
    writeFileSync(file, '0123456789');
    expect((await download(pathToFileURL(file), 10)).toString()).toBe('0123456789');
    await expect(download(pathToFileURL(file), 9)).rejects.toThrow(/over 9 bytes/);
  });

  it('goes over HTTPS to anywhere, and says when it cannot', async () => {
    // Where nothing listens: the port of a server that closed.
    const closed = createServer();
    await new Promise<void>((resolve) => closed.listen(0, '127.0.0.1', resolve));
    const { port } = closed.address() as AddressInfo;
    await new Promise((resolve) => closed.close(resolve));
    const nowhere = new URL(`https://127.0.0.1:${String(port)}/`);
    // Twice, as the second goes through the agent the first made.
    for (let tries = 0; tries < 2; tries += 1) {
      await expect(download(nowhere, 9)).rejects.toThrow(/ECONNREFUSED/);
    }
  });

  it('goes over HTTP only on this computer', async () => {
    await expect(download(new URL(`${base}/away`), 9)).rejects.toThrow(
      /not HTTPS, nor HTTP on this computer/,
    );
  });
});
