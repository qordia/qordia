import type { AgentDesk } from '@qordia/node';
import { type AgentTool, QordiaError } from '@qordia/protocol';

/** The wait before the server looks for the desk again, in ms, while none runs. */
const LOOK_AGAIN_MS = 5_000;
/** The wait after the desk refused the server, in ms, as each try is a record on the desk. */
const REFUSED_WAIT_MS = 60_000;

/**
 * The server's place on the desk, which it takes again each time that it loses it. Taking it asks the
 * desk's user nothing: the first use of a tool does.
 */
export class Place {
  /** Called when the tools may have changed. */
  onTools: () => void = () => undefined;
  /**
   * Called with the desk once its user answered whether to let the server in, and with undefined once
   * the connection ended, as it does after a no.
   */
  onDesk: (desk: AgentDesk | undefined) => void = () => undefined;

  readonly #connect: () => Promise<AgentDesk>;
  #joining: Promise<AgentDesk> | undefined;
  /** Whether the server could not join the desk the last time that it tried. */
  #failed = false;
  /** The connection that the user let in. */
  #entered: AgentDesk | undefined;
  #again: NodeJS.Timeout | undefined;
  #closed = false;

  /** A place on the desk that `connect` joins. */
  constructor(connect: () => Promise<AgentDesk>) {
    this.#connect = connect;
  }

  /** The tools that the server may use now. Rejects with why there are none. */
  async tools(): Promise<AgentTool[]> {
    const { agent } = await this.#join();
    return agent.tools();
  }

  /**
   * Uses a tool, as the desk's agent does. The desk asks its user to let the server in first, unless
   * they have.
   */
  async call(...use: Parameters<AgentDesk['agent']['call']>): Promise<unknown> {
    const joining = this.#join();
    const desk = await joining;
    try {
      const answer = await desk.agent.call(...use);
      this.#enter(desk, joining);
      return answer;
    } catch (error) {
      // The desk answers, even with a refusal, only a server that it let in, or whose connection it
      // ends. A call that the client gave up on fails with the client's own reason.
      if (error instanceof QordiaError) {
        this.#enter(desk, joining);
      }
      throw error;
    }
  }

  /** Leaves the desk for good. */
  async close(): Promise<void> {
    this.#closed = true;
    clearTimeout(this.#again);
    const desk = await this.#joining?.catch(() => undefined);
    await desk?.close();
  }

  /** The user let the server in on `desk`, unless the connection that `joining` made is over. */
  #enter(desk: AgentDesk, joining: Promise<AgentDesk>): void {
    if (this.#joining === joining && this.#entered !== desk) {
      this.#entered = desk;
      this.onDesk(desk);
    }
  }

  #join(): Promise<AgentDesk> {
    if (this.#joining === undefined) {
      clearTimeout(this.#again);
      this.#joining = this.#connect();
      this.#joining.then(
        (desk) => {
          desk.onConnectionChange(() => {
            this.#left();
          });
          if (this.#failed) {
            this.#failed = false;
            this.onTools();
          }
        },
        (error: unknown) => {
          this.#failed = true;
          const { code } = QordiaError.from(error);
          this.#rejoin(code === 'unavailable' ? LOOK_AGAIN_MS : REFUSED_WAIT_MS);
        },
      );
    }
    return this.#joining;
  }

  /** The connection to the desk ended. The next may have other tools, or there may be none. */
  #left(): void {
    this.#entered = undefined;
    this.onDesk(undefined);
    this.#rejoin(0);
    if (!this.#closed) {
      this.onTools();
    }
  }

  /** Joins the desk after `wait` ms, unless a request does before. */
  #rejoin(wait: number): void {
    this.#joining = undefined;
    if (!this.#closed) {
      this.#again = setTimeout(() => {
        // `#join` itself tries again after a failure.
        void this.#join();
      }, wait);
    }
  }
}
