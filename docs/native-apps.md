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

Pages cannot change them. An app opens another by its `appId`, and no call takes a path or an argument.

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
them to the window of another program. It is not in saved layouts or in the manifest's `workspaces` yet, and
FDC3 does not open it: `fdc3.open` and intents find only web apps and the
[programs that join the desk](bridge.md).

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

[Agents](agents.md) cannot open native apps, and the desk lists none to them.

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
- **It opens, and the dock does not show it as open.** That is so for every native app today.
- **It does not offer to save as the desk closes it.** A Windows Forms program is told `TaskManagerClosing`, and
  not `UserClosing`, as the reason. One that offers to save only for the second needs a change for that.
- **It closes at once.** It may have handed over to a copy that runs already, as Excel does.
