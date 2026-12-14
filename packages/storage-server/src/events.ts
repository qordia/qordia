import type { ServerResponse } from 'node:http';

import type { DocumentChanged } from '@qordia/protocol';
import { Limit } from '@qordia/protocol/storage';

import type { Who } from './access';
import { Refusal } from './refusal';

/** How often a stream says it is still open, in ms. */
const ALIVE = 15_000;
/** How long a stream lasts at most, in ms, so desks fetch new tokens. */
const LONGEST = 3_600_000;

/** The streams of changes of each user, to each desk. */
export class Streams {
  /** Each user's open streams, with the desk of each. */
  readonly #open = new Map<string, Map<ServerResponse, string>>();

  /** Opens a stream of the changes to the user's documents of `desk` on `response`. */
  open({ user, until }: Who, desk: string, response: ServerResponse): void {
    const streams = this.#open.get(user) ?? new Map<ServerResponse, string>();
    if (streams.size >= Limit.streamsPerUser) {
      throw new Refusal(429, 'limit_exceeded', 'the user has too many streams of changes open');
    }
    this.#open.set(user, streams.set(response, desk));
    response.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' });
    response.flushHeaders();
    const alive = setInterval(() => response.write(':\n\n'), ALIVE);
    // The stream ends with the token.
    const ends = setTimeout(() => response.end(), Math.min(until - Date.now(), LONGEST));
    // When the desk goes, or the stream ends.
    response.once('close', () => {
      clearInterval(alive);
      clearTimeout(ends);
      streams.delete(response);
      if (streams.size === 0) this.#open.delete(user);
    });
  }

  /**
   * Tells the open desks `desk` of `user` that their documents changed. With `null`, the change is to
   * the team's, so it tells everyone's.
   */
  changed(user: string | null, desk: string, change: DocumentChanged): void {
    const line = `data: ${JSON.stringify(change)}\n\n`;
    for (const streams of user === null ? this.#open.values() : [this.#open.get(user) ?? []]) {
      for (const [response, at] of streams) {
        // A desk too far behind reads everything again when it comes back.
        if (at === desk && !response.write(line)) response.end();
      }
    }
  }
}
