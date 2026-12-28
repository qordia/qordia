// The agent's model, one of OpenAI's.
import { createOpenAI } from '@ai-sdk/openai';

/** The model that an endpoint of the desk's `agents.endpoints` names, which `fetch` asks. */
export function modelAt({ url, model }, fetch) {
  // The desk has the key, which no page or program sees. The SDK wants some text for one.
  return createOpenAI({ baseURL: url, apiKey: 'kept by the desk', fetch })(model.name);
}
