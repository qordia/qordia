/** A language model whose replies a test writes, so that tests of agents need none. */
import { APIS, type Block } from './model-apis';

/** One reply of a scripted model: what it says, the tools it uses, or both. */
export interface ModelTurn {
  text?: string;
  calls?: { name: string; input?: Record<string, unknown> }[];
}

/** Answers as a model's endpoint does: give it to `createDesk` as `endpoints`. */
export interface ScriptedModel {
  (request: Request): Promise<Response>;
  /** What it was asked so far: the body of each request, as the provider's API has it. */
  readonly requests: Record<string, unknown>[];
}

/**
 * A model that gives `turns` in order, one for each request, whatever it is asked. It has the APIs
 * that most SDKs use, Anthropic's Messages, and OpenAI's Responses and Chat Completions, which Ollama
 * has too, and streams its reply if the request says so.
 */
export function scriptedModel(turns: ModelTurn[]): ScriptedModel {
  const requests: Record<string, unknown>[] = [];
  const model = async (request: Request): Promise<Response> => {
    const { pathname } = new URL(request.url);
    const api = APIS.find(({ path }) => pathname.endsWith(path));
    if (api === undefined) {
      return refuses(404, `a scripted model has no ${pathname}`);
    }
    const body = (await request.json()) as Record<string, unknown>;
    const count = requests.push(body);
    const turn = turns[count - 1];
    if (turn === undefined) {
      // No SDK sends a request again after a 400.
      return refuses(400, `the scripted model has no turn ${String(count)}`);
    }
    const blocks = blocksOf(turn, count);
    if (body['stream'] !== true) {
      return Response.json(api.whole(blocks));
    }
    const headers = { 'content-type': 'text/event-stream' };
    return new Response(api.events(blocks).join(''), { headers });
  };
  return Object.assign(model, { requests });
}

function refuses(status: number, message: string): Response {
  const error = { type: 'invalid_request_error', message };
  return Response.json({ type: 'error', error }, { status });
}

function blocksOf({ text, calls = [] }: ModelTurn, turn: number): Block[] {
  const uses = calls.map(({ name, input = {} }, index): Block => {
    return { type: 'tool_use', id: `call_${String(turn)}_${String(index)}`, name, input };
  });
  return text === undefined ? uses : [{ type: 'text', text }, ...uses];
}
