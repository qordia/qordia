# 0023: Agents are apps, judged where every request passes

- Status: accepted
- Date: 2026-12-23
- Milestone: AI1

## Context

A desk will run programs that a language model drives. Such an agent does what the text it reads
leads it to do, and what it reads often goes to a model elsewhere. An app's `permissions` do not
cover that. Any app on the desk may broadcast, raise an intent or read every channel over
`window.fdc3` with no permission and no record, since FDC3 is the contract between apps that the
desk's author chose.

The desk must know which apps are agents, let each do only what its manifest entry says, keep from
it what its user could not copy out of an app, and record what it did. That must hold whichever API
the agent uses: a list of tools that `window.fdc3.broadcast` gets round protects nobody.

## Decision

- **An agent is an app with an `agent` section.** It has an app id, roles, permissions and a place
  in the audit records like any app, with no second identity. The section names its tools: the
  desk's own, and the intents that apps mark for agents, named `<app key>__<intent>`.
- **What an app declares binds an agent.** `interop.userChannels.listensFor` and
  `interop.appChannels[].listensFor` describe an ordinary app. For an agent they are the only
  context types it gets, on the only channels.
- **Rules follow the app, not the API.** `qordia-agents`, a pure crate, says what each platform
  command and each FDC3 request asks for: the app's own business, a tool, or something no agent may
  do. What it does not name is refused, so a new command or request stays closed to agents until
  someone places it.
- **Two entrances, one set of rules.** Platform calls are judged at the start of `Runtime::call`.
  FDC3 messages are judged inside the FDC3 agent, which asks a port, `Judge`, before it answers a
  request and before it gives anyone a context. `Agent::handle` takes the `Judge` as an argument, so
  neither pages, the bridge nor a later transport has a way to the FDC3 agent without it. Checking
  the message before the FDC3 agent reads it was the other choice, but only the FDC3 agent knows
  which app would handle a raise, and which contexts a broadcast would give to whom.
- **A context reaches an agent only if its user could paste a copy into any program.** An app whose
  clipboard setting is `desk`, `app` or `block`, in the manifest or by policy, gives an agent
  nothing. `desk` counts too, as an agent sends what it reads to a model outside the desk.
- **What the desk tells an agent unasked follows its tools.** An agent hears of other apps' windows
  only if it may use `list_windows`, as the events tell the same.
- **Agents only read, until a person can approve.** AI1 runs tools whose risk is `read`. The rest
  are refused with the same record, whichever way they are called.
- **A refused agent is off the desk.** Where machine policy does not allow an agent, the desk is as
  if the manifest did not list it. Leaving out only its `agent` section would make it an ordinary
  app, which may do more.
- **Every use of a tool has a record, and the records are bounded.** `agent.called` is never
  collapsed. The call limit bounds it instead, at 60 a minute for each agent: at that rate an agent
  writes about 43 MB in a day, and the audit folder keeps 64 MiB. Listening is no use of a tool: an
  agent that may read may listen, and each context that then reaches it has a record. So a program
  that joins the desk again gets its listeners back whatever calls it has left.

## Consequences

- An app that uses a model but has no `agent` section is an ordinary app to the desk. The desk's
  author decides, as they decide everything in the manifest, so signing manifests (ADR 0011) is what
  protects a firm from an entry that leaves it out.
- A context that another app reads and broadcasts again counts as that app's.
- A firm whose policy sets the clipboard to `desk` for every app has agents that read no contexts.
- An agent cannot be asked for something by another app yet: no intent is raised at it.
- The FDC3 agent asks the `Judge` for every app, and an ordinary one costs a look-up in a map.
- AI2 adds a third answer beside yes and no, which waits for a person and fails closed.
