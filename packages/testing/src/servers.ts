/** The models and MCP servers outside a test desk, which the test answers for. */
import { fromBase64, toBase64 } from '@qordia/protocol';

import type { DeskOptions } from './options';

/** What the runtime asks of a server: to send a request, to read on in its reply, or to end it. */
export type Outward = { id: number } & (
  | { type: 'send'; method: string; url: string; headers: Record<string, string>; body: string }
  | { type: 'more' }
  | { type: 'end' }
);

/** What came of that: the reply began, went on, or was over, with why if it broke off. */
export type Came =
  | { began: [status: number, headers: [string, string][]] }
  | { part: string }
  | { over: string | null };

/** A request that is under way. */
interface Exchange {
  stop: AbortController;
  reply?: ReadableStreamDefaultReader<Uint8Array> | undefined;
}

export class Servers {
  readonly #answer: DeskOptions['endpoints'];
  readonly #report: (id: number, came: Came) => void;
  readonly #exchanges = new Map<number, Exchange>();

  constructor(answer: DeskOptions['endpoints'], report: (id: number, came: Came) => void) {
    this.#answer = answer;
    this.#report = report;
  }

  /** Does what the runtime `asked`, and reports what comes of it later. */
  take(asked: Outward): void {
    const { id } = asked;
    if (asked.type === 'end') {
      const exchange = this.#exchanges.get(id);
      exchange?.stop.abort();
      exchange?.reply?.cancel().catch(() => undefined);
      this.#exchanges.delete(id);
      return;
    }
    const came = asked.type === 'send' ? this.#send(asked) : this.#read(id);
    came
      .catch((error: unknown): Came => ({ over: String(error) }))
      .then((what) => {
        if (this.#exchanges.has(id)) {
          this.#report(id, what);
        }
      })
      .catch((error: unknown) => {
        console.error('Qordia: the test desk could not take a reply', error);
      });
  }

  async #send(asked: Outward & { type: 'send' }): Promise<Came> {
    const { id, method, url, headers, body } = asked;
    const exchange: Exchange = { stop: new AbortController() };
    this.#exchanges.set(id, exchange);
    if (this.#answer === undefined) {
      throw new Error('the test desk has no `endpoints` to answer it');
    }
    const { signal } = exchange.stop;
    const sent = body === '' ? null : fromBase64(body);
    const response = await this.#answer(new Request(url, { method, headers, body: sent, signal }));
    exchange.reply = response.body?.getReader();
    return { began: [response.status, [...response.headers]] };
  }

  async #read(id: number): Promise<Came> {
    const read = await this.#exchanges.get(id)?.reply?.read();
    return read?.value === undefined ? { over: null } : { part: toBase64(read.value) };
  }
}
