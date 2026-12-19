---
'@qordia/protocol': minor
'@qordia/module': minor
'@qordia/intent-resolver': patch
---

The messages of a desk's local bridge, for programs outside the desk: `WscpMessage`, the handshake
that the draft FDC3 WebSocket Connection Protocol 1.0 defines, `QordiaMessage`, Qordia's own calls
and events beside FDC3's, and `BridgeFile`, where a running desk's bridge listens.

A `Choice` that the intent resolver is asked about may have a `program` (`ChoiceProgram`): a running
program of an app of `type` `other`, with its place among its app's programs. The intent resolver
shows it as a running program, not as a new window.
