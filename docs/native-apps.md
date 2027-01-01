# Native apps

A desk can start programs that are not web apps, such as Excel, a WPF blotter or an in-house tool in C++.
Each is an entry in the manifest beside the web apps, and the user opens it from the same dock and launcher.
Nobody compiles anything, and the program needs no change.

```json
{
  "appId": "risk",
  "title": "Risk Monitor",
  "type": "native",
  "details": {
    "path": "%ProgramFiles%\\Acme\\Risk\\Risk.exe",
    "arguments": "/desk london /book \"Rates EMEA\""
  },
  "categories": ["risk"],
  "native": { "instances": "one", "closeWithDesk": false }
}
```

`qordia add app risk --native "%ProgramFiles%\Acme\Risk\Risk.exe"` writes such an entry, and `qordia doctor`
says whether the program can start on your computer.

Native apps start on Windows. On macOS and Linux the desk lists them as unavailable.

## Which program

`details.path` names an `.exe` in one of three ways:

| Path | What it is |
|---|---|
| `C:\Tools\risk.exe`, `%ProgramFiles%\Acme\risk.exe` | A full path on a drive. It may start with `%ProgramFiles%`, `%ProgramFiles(x86)%` or `%LocalAppData%`, and has no other variable |
| `./tools/risk/risk.exe` | A path in the desk's folder, for a desk that opens from a file. It has to be there once links are followed. `qordia package --installer` [takes its folder along](#with-an-installer) |
| `excel.exe` | A name that the program's installer registered in Windows' `App Paths` for every user of the computer. The desk does not look in the `PATH`, in the current folder or in the user's own list |

A path to another computer (`\\server\share`) is refused, and so is a script, a shortcut and one of Windows'
shells, such as `cmd.exe` or `powershell.exe`.

### With an installer

An [installer](cli.md#an-installer) of the desk holds the program's whole folder, less files and folders whose
names start with a dot, such as `.env`. Close the program before you update or remove the desk: Windows does not
let a setup program replace one that runs, and it may run on after the desk quits.

## Arguments

`details.arguments` is one line, at most 4,096 bytes and 64 arguments. It splits as a command line on
Windows does: at spaces, except between double quotes. In JSON, `\"` is a double quote and `\\` is a
backslash. The program gets exactly those arguments. No shell reads them, so `%PATH%`, `&` and `>` are only
text.

Pages cannot change them. An app opens another by its `appId`, and no call takes a path or an argument. A
context [adds some](#a-context-as-arguments) only where the manifest says so.

## How it runs

- **`native.instances`**: `many`, the default, starts the program each time the user opens it. `one` brings
  the one that this desk started to the front. Keep `many` for a program that itself runs only once, above
  all if it goes on in the tray with no window: started again, it shows itself, which the desk cannot make
  it do.
- **`native.closeWithDesk`**: `false` by default, and the program runs on when the user quits the desk or
  signs out. If `true`, the desk then asks its windows to close, as Task Manager does, so it can offer
  to save. What still runs after 10 seconds is ended.

Its folder is the program's current folder. A program that needs an administrator does not start,
unless the desk itself runs as one. The desk does not start a program again when it ends, and runs at
most 32 at a time.

Many programs start through a small one that ends at once. The app counts as running until every program
that it started has ended.

A native app takes none of `window`, `session`, `protection`, `theme` and `agent`, as the desk cannot apply
them to the window of another program. It is not in saved layouts or in the manifest's `workspaces` yet.

## Contexts and intents

With `interop` in its entry, as for any app, a native app handles intents: the user finds it in the intent
resolver beside the web apps, and `fdc3.open` and `fdc3.raiseIntent` start it. Say in `native` how it gets the
context:

| | `native.contexts` | `native.fdc3` |
|---|---|---|
| For | A program that knows nothing of Qordia | A program that [joins the desk](#a-program-that-speaks-fdc3) |
| It gets the context | In its arguments, as it starts | As a web app does, as often as one is sent |
| A raised intent resolves | Once it has started, with no result | Once it has the context, with the result that it returns |
| Raised again while it runs | It starts again, or with `instances: "one"` the raise fails | The user picks it or a new one, or with `instances: "one"` it gets the context |

An entry with neither only starts, so open it with `windows.open`. `fdc3.open` starts it too, and then rejects
with `ApiTimeout` after 30 seconds, as FDC3 has it for an app that never joins. `qordia validate` refuses an
entry that lists intents and cannot take their contexts.

### A context as arguments

```json
{
  "appId": "risk",
  "title": "Risk Monitor",
  "type": "native",
  "details": { "path": "%ProgramFiles%\\Acme\\Risk\\Risk.exe", "arguments": "/desk london" },
  "interop": {
    "intents": { "listensFor": { "ViewRisk": { "contexts": ["fdc3.instrument"] } } }
  },
  "native": {
    "contexts": { "fdc3.instrument": ["/symbol", "{id.ticker}"] }
  }
}
```

`contexts` lists, for each type of context, the arguments that follow those of `details`. Raised with the
instrument AAPL, `ViewRisk` starts `Risk.exe` with `/desk`, `london`, `/symbol` and `AAPL`.

Each entry of the list is one argument, whatever the context holds. `{id.ticker}` stands for the text or
number at `id.ticker` in the context. Write a brace twice for one that is only text. An entry may have text
around a placeholder, such as `--symbol={id.ticker}`.

A context comes from another app, so the desk starts nothing for a value that could change what the
arguments mean:

- one that is missing, empty, or neither text nor a number
- one longer than 1 KiB, or that makes the arguments longer than 4,096 bytes together
- one with a double quote, a line break or another control character, or one of the few characters that
  Windows turns into a quote, a dash, a slash or `@` for older programs
- one that starts the argument with `-`, `/` or `@`, which programs read as an option or a file of arguments

The raise then fails with `IntentDeliveryFailed`, and `open` with `ErrorOnLaunch`. The log and the audit record
say which entry and which rule, and never the value. List a context only for arguments that the program reads as
data: the desk cannot know what the program does with a ticker.

If the program itself passes its arguments on to the copy that runs, leave `instances` at `many`.

[`examples/native-desk.json`](https://github.com/qordia/qordia/blob/main/examples/native-desk.json) charts an
instrument from the example blotter in a window of Microsoft Edge, which Windows comes with. In the repository,
`pnpm dev:native` opens it.

### A program that speaks FDC3

```json
{
  "appId": "quotes",
  "title": "Quotes",
  "type": "native",
  "details": { "path": "%ProgramFiles%\\Acme\\Quotes\\Quotes.exe" },
  "interop": {
    "intents": {
      "listensFor": { "ViewQuote": { "contexts": ["fdc3.instrument"], "resultType": "fdc3.valuation" } }
    }
  },
  "native": { "fdc3": true }
}
```

The desk gives the program the bridge's address and a secret to join with, in environment variables. On
Node.js, `connect()` of [`@qordia/node`](node.md#a-program-that-the-desk-starts) does the rest. A program in
another language reads [three variables](bridge.md#programs-the-desk-starts) and speaks the messages of the
bridge itself, as the Rust and .NET templates of extensions do.

It is then an app like any other. It raises intents, broadcasts, returns results, and calls
[the platform](bridge.md#qordias-calls) as its `permissions` allow. It has 30 seconds from its start to join and
to listen for the intent, or the raise fails.

- **A program that loses its connection** joins again as the same instance, on the same user channel. [Its
  secret](bridge.md#programs-the-desk-starts) works until it ends.
- **A process that the program starts** inherits those variables, and takes the program's place if it joins
  with them. Start it without them.
- **The user may also start it without the desk.** It then joins as a [program of an app of `type`
  `other`](bridge.md#finding-the-desk) does, and is another instance each time.
- **It closes itself.** `fdc3.close()` fails with `ErrorOnClose`, as the desk does not have its windows.

The user puts a program that has joined on a user channel in [the dock](modules.md#qordias-own-modules), with
`showChannels` on.

## Open one from an app

An app with the `apps.launch` permission opens a native app as it opens any other:

```ts
import { windows } from '@qordia/platform';

const opened = await windows.open('risk');
if ('native' in opened) {
  console.log(`${opened.title} runs`);
} else {
  await windows.focus(opened.instanceId);
}
```

It resolves once the program runs, with its `instanceId`, `appId` and `title`. The desk does not have the
program's windows, so they are not in `windows.list()`, and `move`, `snap` and the rest take none of them. The
program's own start decides where it opens, so `open` takes no `position`, `route` or other option for it.

If the program does not start, `open` rejects:

| Code | Why |
|---|---|
| `permission_denied` | Policy does not allow it, or a link leads out of the desk's folder |
| `not_found` | It is not there |
| `unavailable` | Windows does not start it, it needs an administrator, or this is not Windows |
| `limit_exceeded` | The desk runs 32 native apps |
| `timeout` | It took too long to start |

`windows.apps()` lists native apps too, with `native: true`, and with `unavailable`, a reason for people,
while the program cannot start. The dock and the launcher show such an app dimmed with that reason. The user
can still press it, which looks again.

[Agents](agents.md) may use native apps. The user [approves each use](agents.md#native-apps), and sees the
program and its arguments.

## Which desks start programs

A desk that opens from a file on the computer, or from its own installer, starts what its manifest lists.
IT can narrow that with [`AllowedNativeApps`](policy.md#programs-in-allowednativeapps), by path, by folder or
by who signed the program, or turn native apps off with `NativeAppsEnabled`.

A desk from a URL, a `qordia://` link or a share starts nothing until the computer's policy lists the program
and also says which desks open.

The runtime checks the file that it then starts: nobody can change or swap it in between. A signature counts
only if the file is unchanged since. [ADR 0031](adr/0031-native-apps.md) has what this protects against, and
what it does not. The [audit records](telemetry.md) `app.launched`, `app.closed` and `app.rejected` name the
program, and never its arguments.

## When it does not open

`qordia doctor`, in the desk's folder, says for each native app where its program was found, or why it cannot
start. The user sees the same reason in the dock.

- **A name such as `risk.exe` is not found.** Its installer registered it for one user, or not at all. Give
  its full path.
- **It opens, and the dock does not show it as open.** The dock shows only programs that
  [join the desk](#a-program-that-speaks-fdc3).
- **A raised intent waits, and then fails.** The program did not join within 30 seconds, or does not listen
  for that intent. Only a process that the desk started, or one that it started in turn, has a secret that
  works. A copy that ran already has none, nor does a process that Windows started for the program.
- **It does not offer to save as the desk closes it.** A Windows Forms program is told `TaskManagerClosing`, and
  not `UserClosing`, as the reason. One that offers to save only for the second needs a change for that.
- **It closes at once.** It may have handed over to a copy that runs already, as Excel does.
