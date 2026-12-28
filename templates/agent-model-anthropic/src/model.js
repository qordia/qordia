// The agent's model, one of Anthropic's.
import { createAnthropic } from '@ai-sdk/anthropic';

/** The model that an endpoint of the desk's `agents.endpoints` names, which `fetch` asks. */
export function modelAt({ url, model }, fetch) {
  // The desk has the key, which no page or program sees. The SDK wants some text for one.
  return createAnthropic({ baseURL: url, apiKey: 'kept by the desk', fetch })(model.name);
}
