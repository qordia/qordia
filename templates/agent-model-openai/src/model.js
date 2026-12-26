// The agent's model, one of OpenAI's.
import { createOpenAI } from '@ai-sdk/openai';

/** The model at `endpoint`, one of the desk's `agents.endpoints`, which `fetch` of the desk asks. */
export function modelAt({ url }, fetch) {
  // The desk has the key, which no page or program sees. The SDK wants some text for one.
  return createOpenAI({ baseURL: url, apiKey: 'kept by the desk', fetch })('{{model}}');
}
