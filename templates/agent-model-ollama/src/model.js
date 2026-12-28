// The agent's model, which Ollama runs on this computer. Any other server with OpenAI's Chat
// Completions API works too.
import { createOpenAICompatible } from '@ai-sdk/openai-compatible';

/** The model that an endpoint of the desk's `agents.endpoints` names, which `fetch` asks. */
export function modelAt({ id, url, model }, fetch) {
  return createOpenAICompatible({ name: id, baseURL: url, fetch })(model.name);
}
