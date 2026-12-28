/** The model that the desk's manifest names, by the API that it says the endpoint has. */
import type { Gateway, GatewayEndpoint } from '@qordia/platform';
import {
  type LanguageModel,
  type ToolLoopAgentSettings,
  defaultSettingsMiddleware,
  wrapLanguageModel,
} from 'ai';

/** An endpoint of the desk's `agents.endpoints` that says which model to ask for. */
export type ModelEndpoint = GatewayEndpoint & Required<Pick<GatewayEndpoint, 'model'>>;

export function hasModel(endpoint: GatewayEndpoint): endpoint is ModelEndpoint {
  return endpoint.model !== undefined;
}

/** Anthropic wants a limit, and its SDK sets a low one for a model newer than itself. */
const LONG_ANSWERS = defaultSettingsMiddleware({ settings: { maxOutputTokens: 32_000 } });

/** The model of `endpoint`, which `fetch` asks. Only the code of its API loads. */
export async function modelAt(
  { url, model: { name, api } }: ModelEndpoint,
  fetch: Gateway['fetch'],
): Promise<LanguageModel> {
  const options = { baseURL: url, apiKey: 'kept by the desk', fetch };
  switch (api) {
    case 'anthropic-messages': {
      const { createAnthropic } = await import('@ai-sdk/anthropic');
      return wrapLanguageModel({ model: createAnthropic(options)(name), middleware: LONG_ANSWERS });
    }
    case 'openai-responses': {
      const { createOpenAI } = await import('@ai-sdk/openai');
      return createOpenAI(options).responses(name);
    }
    case 'openai-chat-completions': {
      const { createOpenAICompatible } = await import('@ai-sdk/openai-compatible');
      return createOpenAICompatible({ name: 'desk', baseURL: url, fetch })(name);
    }
  }
}

/** Has Anthropic cache what a chat repeats, and OpenAI keep nothing of it. */
export const PROVIDER_OPTIONS: NonNullable<ToolLoopAgentSettings['providerOptions']> = {
  anthropic: { cacheControl: { type: 'ephemeral' } },
  openai: { store: false },
};
