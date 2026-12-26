import type { Tool } from '@modelcontextprotocol/client';
import { toBase64 } from '@qordia/protocol';

import type { McpOptions } from './mcp';
import { inTurn } from './turns';

/** Hashes of tools' definitions, by the server's names for them. */
type Hashes = Readonly<Record<string, string>>;

/**
 * The definitions of an MCP server's tools that the person accepted, a hash of each. One stays when
 * the server drops its tool, so that the tool cannot come back as new.
 */
export class Pins {
  readonly #key: string;
  readonly #state: McpOptions['state'];
  readonly #approve: McpOptions['approve'];
  /** The hashes of those that the person did not accept, so that they are asked once. */
  readonly #declined = new Set<string>();
  /** Those that this client saw, as another window that keeps its own may write over one. */
  #seen: Hashes = {};
  /** So that the person is asked once of a change that two listings find. */
  readonly #listings = inTurn();

  constructor(endpoint: string, { state, approve }: Omit<McpOptions, 'gateway'>) {
    this.#key = `mcp-tools.${endpoint}`;
    this.#state = state;
    this.#approve = approve;
  }

  /** Whether `tool` is as the person accepted it. */
  async has(tool: Tool): Promise<boolean> {
    const known = { ...this.#seen, ...(await this.#kept()) };
    return known[tool.name] === (await hashOf(tool));
  }

  /**
   * Those of `tools`, by the names that a model gets, that the person accepts as they are now, with
   * those names. It asks them of one that changed.
   */
  accepted(tools: ReadonlyMap<string, Tool>): Promise<Tool[]> {
    return this.#listings(async () => {
      const kept = await this.#kept();
      const known = { ...this.#seen, ...kept };
      const accepted: Tool[] = [];
      const fresh: Record<string, string> = {};
      for (const [name, tool] of tools) {
        const hash = await hashOf(tool);
        const named = { ...tool, name };
        const before = known[tool.name];
        if (before === hash) {
          accepted.push(named);
        } else if (before === undefined || (await this.#agreed(hash, named))) {
          accepted.push(named);
          fresh[tool.name] = hash;
        }
      }
      // Other windows may have kept some while the person decided.
      const asked = Object.keys(fresh).length > 0;
      await this.#keep(fresh, asked ? await this.#kept() : kept);
      return accepted;
    });
  }

  /** Whether the person agrees to `tool`, which now has `hash`. */
  async #agreed(hash: string, tool: Tool): Promise<boolean> {
    if (this.#declined.has(hash)) {
      return false;
    }
    const agreed = await this.#approve(tool);
    if (!agreed) {
      this.#declined.add(hash);
    }
    return agreed;
  }

  /** Keeps `fresh` beside those that are `kept`. */
  async #keep(fresh: Hashes, kept: Hashes): Promise<void> {
    const all = { ...this.#seen, ...kept, ...fresh };
    this.#seen = all;
    if (Object.entries(all).some(([name, hash]) => kept[name] !== hash)) {
      await this.#state.set(this.#key, all);
    }
  }

  async #kept(): Promise<Hashes> {
    return ((await this.#state.get(this.#key)) ?? {}) as Hashes;
  }
}

/** The SHA-256 of what `tool` tells a model, whatever the order of the keys in its schemas. */
async function hashOf(tool: Tool): Promise<string> {
  const { name, title, description, inputSchema, outputSchema } = tool;
  const text = JSON.stringify(
    { name, title, description, inputSchema, outputSchema },
    (_, value: unknown) => (isObject(value) ? Object.fromEntries(sorted(value)) : value),
  );
  const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(text));
  return toBase64(new Uint8Array(hash));
}

function isObject(value: unknown): value is object {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function sorted(value: object): [string, unknown][] {
  return Object.entries(value).sort(([one], [other]) => (one < other ? -1 : 1));
}
