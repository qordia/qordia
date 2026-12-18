import type { AddressInfo, Server } from 'node:net';

/** Has `server` listen on 127.0.0.1 at `port`, and gives the port it listens at. */
export function listen(server: Server, port: number): Promise<number> {
  return new Promise((done, failed) => {
    server.once('error', failed);
    server.listen(port, '127.0.0.1', () => {
      done((server.address() as AddressInfo).port);
    });
  });
}
