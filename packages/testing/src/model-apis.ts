/** How the APIs of models say what a scripted model answers: whole, or as the events of a stream. */

/** A part of a reply, as Anthropic's API has it. */
export type Block =
  | { type: 'text'; text: string }
  | { type: 'tool_use'; id: string; name: string; input: Record<string, unknown> };

const usesTools = (blocks: Block[]) => blocks.some(({ type }) => type === 'tool_use');

/** An event of a stream. */
interface Event {
  type: string;
  [field: string]: unknown;
}

/** Anthropic's Messages API. */
const messages = {
  path: '/messages',

  whole(content: Block[]) {
    return {
      id: 'msg_test',
      type: 'message',
      role: 'assistant',
      model: 'scripted',
      content,
      stop_reason: usesTools(content) ? 'tool_use' : 'end_turn',
      stop_sequence: null,
      usage: { input_tokens: 1, output_tokens: 1 },
    };
  },

  events(blocks: Block[]): string[] {
    const { stop_reason, stop_sequence, usage, ...rest } = this.whole(blocks);
    const message = { ...rest, content: [], stop_reason: null, stop_sequence, usage };
    const events = [
      { type: 'message_start', message },
      ...blocks.flatMap((block, index) => {
        const [content_block, delta] =
          block.type === 'text'
            ? [
                { ...block, text: '' },
                { type: 'text_delta', text: block.text },
              ]
            : [
                { ...block, input: {} },
                { type: 'input_json_delta', partial_json: JSON.stringify(block.input) },
              ];
        return [
          { type: 'content_block_start', index, content_block },
          { type: 'content_block_delta', index, delta },
          { type: 'content_block_stop', index },
        ];
      }),
      { type: 'message_delta', delta: { stop_reason, stop_sequence }, usage: { output_tokens: 1 } },
      { type: 'message_stop' },
    ];
    return events.map(eventOf);
  },
};

/** OpenAI's Chat Completions API. */
const chatCompletions = {
  path: '/chat/completions',

  whole(blocks: Block[]) {
    return this.reply('chat.completion', { message: this.message(blocks) }, blocks);
  },

  events(blocks: Block[]): string[] {
    const { tool_calls, ...message } = this.message(blocks);
    const calls = tool_calls?.map((call, index) => ({ index, ...call }));
    const delta = { ...message, ...(calls && { tool_calls: calls }) };
    const chunk = this.reply('chat.completion.chunk', { delta }, blocks);
    return [`data: ${JSON.stringify(chunk)}\n\n`, 'data: [DONE]\n\n'];
  },

  message(blocks: Block[]) {
    const texts = blocks.flatMap((block) => (block.type === 'text' ? block.text : []));
    const calls = blocks.flatMap((block) => {
      if (block.type === 'text') {
        return [];
      }
      const { id, name, input } = block;
      return { id, type: 'function', function: { name, arguments: JSON.stringify(input) } };
    });
    return {
      role: 'assistant',
      content: texts[0] ?? null,
      ...(calls.length > 0 && { tool_calls: calls }),
    };
  },

  reply(object: string, says: object, blocks: Block[]) {
    const finish_reason = usesTools(blocks) ? 'tool_calls' : 'stop';
    return {
      id: 'chatcmpl-test',
      object,
      created: 0,
      model: 'scripted',
      choices: [{ index: 0, ...says, finish_reason }],
      usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 },
    };
  },
};

/** OpenAI's Responses API. */
const responses = {
  path: '/responses',

  whole(blocks: Block[]) {
    return {
      id: 'resp_test',
      object: 'response',
      created_at: 0,
      status: 'completed',
      model: 'scripted',
      output: blocks.map((block, index) => this.item(block, index)),
      usage: { input_tokens: 1, output_tokens: 1, total_tokens: 2 },
    };
  },

  events(blocks: Block[]): string[] {
    const response = this.whole(blocks);
    const events = [
      { type: 'response.created', response: { ...response, status: 'in_progress', output: [] } },
      ...blocks.flatMap((block, output_index): Event[] => {
        const item = this.item(block, output_index);
        const at = { output_index, item_id: item.id };
        const added = { type: 'response.output_item.added', output_index };
        const done = { type: 'response.output_item.done', output_index, item };
        if (item.type === 'function_call') {
          const { arguments: delta } = item;
          return [
            { ...added, item: { ...item, arguments: '' } },
            { type: 'response.function_call_arguments.delta', ...at, delta },
            done,
          ];
        }
        const [part] = item.content;
        const inPart = { ...at, content_index: 0 };
        return [
          { ...added, item: { ...item, content: [] } },
          { type: 'response.content_part.added', ...inPart, part: { ...part, text: '' } },
          { type: 'response.output_text.delta', ...inPart, delta: part.text },
          done,
        ];
      }),
      { type: 'response.completed', response },
    ];
    return events.map((event, sequence_number) => eventOf({ ...event, sequence_number }));
  },

  item(block: Block, index: number) {
    const status = 'completed';
    if (block.type === 'text') {
      const part = { type: 'output_text', text: block.text, annotations: [] };
      const id = `msg_${String(index)}`;
      return { type: 'message' as const, id, role: 'assistant', status, content: [part] as const };
    }
    const { id: call_id, name, input } = block;
    const id = `fc_${call_id}`;
    const args = JSON.stringify(input);
    return { type: 'function_call' as const, id, call_id, name, arguments: args, status };
  },
};

export const APIS = [messages, chatCompletions, responses];

function eventOf(event: Event): string {
  return `event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`;
}
