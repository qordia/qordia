// The agent's model, which Ollama runs on this computer: `ollama pull {{model}}` gets it. Any other
// server with OpenAI's Chat Completions API works too.
import { createOpenAICompatible } from '@ai-sdk/openai-compatible';

/** The model at `endpoint`, one of the desk's `agents.endpoints`, which `fetch` of the desk asks. */
export function modelAt({ id, url }, fetch) {
  return createOpenAICompatible({ name: id, baseURL: url, fetch })('{{model}}');
}
