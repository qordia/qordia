# 0032: Native apps and FDC3

- Status: accepted
- Date: 2027-01-01
- Milestone: NA2 (docs/NATIVE_APPS_PLAN.md)

## Context

A desk starts programs (ADR 0031), and FDC3 did not reach them: `fdc3.open` and intents found web apps and
the programs that had joined over the bridge by themselves (ADR 0019). Some programs speak FDC3, through
`@qordia/node` or a library in their language, and can join. Most never will, and take what they should show
as arguments: `risk.exe /symbol AAPL`.

A context comes from another app, so it is untrusted input to a command line. In FDC3 3.0, `open` and raised
intents fail if the app never connects. And a program's place on the bridge ended with its connection, so one
that lost it came back as another instance.

## Decision

- **A native app says how it takes a context,** in its manifest entry. `native.fdc3` is for a program that joins
  the desk. `native.contexts` has the arguments for each type of context, for one that does not. The
  entry's `interop` lists its intents, as for any app, so the resolver and `findIntent` need nothing new.
- **A start has a secret of its own.** The program gets the bridge's address, its app's id and a new secret in
  its environment, and the desk keeps the secret's hash with the instance that it started. The secret
  works while a process of that start runs, and only for the user who was signed in then. The desk asks the
  start's job object whether one runs. The program may join any number of times.
- **Joining again is the same instance.** FDC3 treats a dropped connection like a page that goes away: the
  instance cannot be found, what waits on it fails at once, and it has its user channel when it is back. A
  newer connection of an instance takes the place of the one before, which closes with 4409.
- **The desk stands in for a program that does not speak FDC3.** `open` and raises succeed once the program has
  started with the context's arguments, and a raise's result is empty. This departs
  from FDC3 3.0, whose text has `open` reject for every app that does not connect. To `qordia-fdc3` it is one
  input, which says that an instance was given what it was launched with. The desktop agent never learns what a
  program is.
- **A value fills an argument and never makes one.** The manifest gives a list with an entry for each
  argument, each is filled once, and nothing is split after that. A value that could end an
  argument, start an option or pass a limit refuses the start, and nothing is escaped, cut or replaced. The
  rules cover both of Windows' parsers, and programs that read their arguments in an ANSI code page, where
  Windows turns some characters into quotes and dashes.
- **The user approves everything an agent asks of a native app, each time.** A program that starts runs outside
  the desk's rules. So no standing grant covers it, nor is there an "Allow until sign-out", and the
  approval shows the program and each argument that the context adds. An intent of a native app cannot be marked
  `read` either, so an agent asks the user even to read something from a program that has joined.

## What this protects against

- **A hostile context.** It can pick which instrument a program opens. It cannot add an argument, an option,
  a file of arguments (`@file`) or a second command.
- **A program that outlives its start.** Once its last process ended, or another user signed in, its secret
  joins nobody.
- **A misled agent.** It starts no program, and opens or raises nothing at one, that the user did not see
  and approve. What it shares on a channel follows the rules for sharing with any app.

## What it does not protect against

- **Other software of the same user.** It can read the bridge file, which has a secret of the app, and the
  environment of the user's processes. The secret of a start says which instance a program is. It is no
  boundary between the user's programs.
- **What a program does with a value.** A ticker that the rules accept may still mean something to the program.
  List only contexts for arguments that it reads as data.
- **A child of the program.** It inherits the environment, and if it joins as the same app it takes its
  parent's place.

## Consequences

- `fdc3.open` of a program that neither joins nor lists the context starts it, and rejects with `ApiTimeout`,
  as FDC3 has it.
- A program that should join, and hands over to a copy that runs already and ends, never joins, so `open` and
  raises fail. One that takes its context as arguments may do so.
- A program outside its job, as one that a service starts is, has no valid secret. It can join with the one in
  the bridge file, as another instance.
- A raise at a program that takes its context as arguments, and that runs already, fails: the desk cannot give
  it more.
- Programs are on the desk without a window. Channel pickers get them from `channels.programs()`, which needs
  `channels.manage`, and the dock shows them. So the FDC3 conformance suite runs whole over the bridge.
- `fdc3.close()` from a program fails with `ErrorOnClose`. A program closes itself.
- Headless desks, macOS and Linux start no native app, and neither does `@qordia/testing`.

## What we did not choose

- **DDE, COM and named pipes** to hand a context to a running program. Each program has its own, and the bridge
  is the one that the desk has (NA6 may add another).
- **A number for each connection,** to tell an old one from the one that took its place. The runtime compares
  the connections themselves.
- **Escaping a value** so that it fits. Each program reads its command line in its own way, so only what all
  of them read the same may pass.
- **The arguments as one template line,** such as `/symbol {id.ticker}`, split once it is filled. That is how
  a value becomes two arguments.
