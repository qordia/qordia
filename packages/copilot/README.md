# @qordia/copilot

The copilot of a Qordia desk: a chat in a window of its own, which sees what the desk's apps share on
its channel, and opens apps and arranges windows when it is asked to. The desk asks its user before each
change. It runs on the model that the desk's `qordia.json` names, from Anthropic, OpenAI, or a server
that speaks OpenAI's Chat Completions, such as Ollama.

In the folder of a desk:

```sh
npx qordia add copilot
```

It is one page, built only on Qordia's public packages, so any part of it can be done another way. See
[docs/copilot.md](../../docs/copilot.md).
