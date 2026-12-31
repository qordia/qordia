# @qordia/copilot

## 0.1.0

### Minor Changes

- 63f70b0: `@qordia/copilot` is Qordia's copilot: a chat in a window of the desk, which sees what the apps share on
  its channel, opens apps and shares contexts as it is asked to, and shows each step. It runs on the model
  that the desk's `qordia.json` names, of Anthropic, OpenAI or a server such as Ollama.
  
  `qordia add copilot` installs it and lists it in the manifest, and `qordia remove agent copilot` takes it
  out. `qordia dev` opens an app that is an installed package as it is, and starts no dev server for it.

### Patch Changes

- 3fca3e1: The packages have keywords on npm, and link to their pages on qordia.app. The docs have a page on
  micro-frontends, which `qordia mcp` serves too.
