# 0024: A person approves what agents change

- Status: accepted
- Date: 2026-12-23
- Milestone: AI2

## Context

Since ADR 0023 the desk knows which apps are agents and judges every call they make, but an agent
only reads. To let one change something, somebody must agree to it, and a model that reads text from
other apps must not be able to talk its way past them. The answer has to come from the person at the
desk, about the very thing the agent asked for, and anything short of a yes has to mean no.

The desk also has to show what agents do while they do it, and let the person stop one.

## Decision

- **The runtime asks, in a window of its own.** Approvals are no module and no interceptor, as a
  module that could answer them could approve its own agent. The page is on the theme's scheme, like
  the splash, with no script, no capability and no way to call the desk. It is served to its own
  window only, by the label of the webview that asks for it.
- **An answer is a link that only its window's navigation handler takes.** The page links to
  addresses under its own id, and the handler of that window compares, reports the answer and cancels
  the navigation. Whatever requests such an address otherwise gets nothing. No command answers an
  approval, so no page, module or program has one to call. The first answer uses the approval up.
- **The window never takes the keyboard.** A key meant for another window cannot answer. An answer
  counts only after a second in which nobody clicked in an approval's window and none showed or
  closed, so neither does a click that was under way, nor the second of a double click, which may land
  on the next approval in the same place. Browsers do the same for their permission prompts.
- **What the agent sends is what the window shows:** the first fields of a context, then those of the
  metadata that an app may give with one, and how many more there are.
- **Everything but a yes is a no:** no answer in 60 seconds, a closed or failed window, a session
  that locks, expires or ends, an agent that leaves or is stopped, and a desk without windows, at
  once. Windows' own lock screen is not seen by the desk, so there the 60 seconds count.
- **What was approved is what runs.** The runtime keeps the request, and after a yes gives the same
  one to the same rules again, which let it through only if it is that request and its tool and
  target are still those the person saw. The FDC3 agent keeps nothing: its `Judge` has a third
  verdict, `Hold`, on which it leaves the request to the judge. `holding.rs` could not serve, as a
  broadcast it holds for too long is delivered.
- **"Allow until sign-out" covers a tool and its target,** such as opening one app, or sharing on one
  channel. Other hosts let a person allow a tool whole. Here the tools are few and broad, and one yes
  to `raise_intent` would open every intent on the desk. It is never offered for a tool marked
  `irreversible`, nor for a new workspace: to save that again would replace it, which is another
  question. The grants are in memory, so a new run of the desk asks again.
- **Policy only narrows.** `AgentApprovals` may have reads ask too, and `AgentStandingGrants` may
  take "Allow until sign-out" away. The plan had a value that let changes through without asking.
  That would have made policy loosen the default, so there is none.
- **A window an agent touched says so** until its user next goes to it: its title names the agent, and
  its title bar has the theme's colour for agents where the system lets the desk colour it. Nothing
  tells the desk why a window gets the keyboard, so for 3 seconds after the mark a window that gets it
  keeps the mark. A window that an agent opens does not take the keyboard.
- **A stopped agent is off the desk,** as if the manifest did not list it, for the rest of the run and
  through sign-outs. Its windows close, its programs are disconnected, and nothing starts it again.
- **An intent marked `read` starts no app,** since a new window is a change that somebody sees. A raise
  of one whose app does not run is a use of `raise_intent`. One marked `change` or `irreversible` keeps
  its own tool, which asks in any case and keeps the rules of its mark.
- **Where policy has reads ask, so does what tells an agent of apps or contexts on the way:** a raise
  that several apps handle, whose answer names them, and a listener that follows the agent from one user
  channel to the next, whose approval says so.
- **An agent's notification has a title and a text only.** The notification center raises a button's
  intent in its own name, where no rule for agents applies.

## Consequences

- An agent waits up to a minute for a person, so `window.fdc3` in an agent's window and
  `@qordia/node` wait that much longer than they do for other apps. Another FDC3 client may give up
  sooner, and a yes that comes later still acts.
- Several agents may each have a window waiting. One agent has one, and what else it asks for
  meanwhile that needs approval is refused.
- A program that runs as the same user can move the mouse or drive the window through the system's
  accessibility interface. The desk does not defend against that, as such a program can do what the
  user can.
- The system may show nothing of the window to a screen reader until its user goes there, so the desk
  also sends a system notification.
- The hash of a tool's description that the plan wanted is not there: a grant lasts one run, and the
  descriptions come from the manifest read as it starts. AI4 needs one for tools from outside.
