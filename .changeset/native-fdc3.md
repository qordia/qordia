---
'@qordia/cli': minor
'@qordia/node': minor
'@qordia/platform': minor
'@qordia/protocol': minor
'@qordia/module': minor
'@qordia/dock': minor
'@qordia/testing': minor
'@qordia/sdk-fdc3': patch
'@qordia/runtime-win32-x64': minor
'@qordia/runtime-win32-arm64': minor
'@qordia/runtime-darwin-universal': minor
'@qordia/runtime-linux-x64': minor
---

Native apps take part in FDC3. `fdc3.open` and raised intents start them, and the intent resolver lists them.
In the manifest, `native.contexts` gives the arguments that a program starts with for a context, such as
`["/symbol", "{id.ticker}"]`, and `native.fdc3` says that a program joins the desk itself.

A program that the desk started joins with `connect()` of `@qordia/node` and no `appId`. After a dropped
connection it is the same instance, on the same user channel.

`channels.programs()` lists the programs on the desk, and `channels.join` puts one on a user channel. The dock
shows them, and with `showChannels` their channels.

Agents may open native apps and raise intents at them. The user approves each use, and sees the program and its
arguments.
