# Supported platforms

Where the Qordia runtime runs, what it needs there, and what is tested. A platform marked
supported, and not tested, is one we fix when it breaks; tell us on
[GitHub](https://github.com/qordia/qordia/issues).

## Windows

| Windows | Supported | Tested |
|---|---|---|
| Windows 11, x64 and Arm64 | Yes | x64, by hand. Arm64 is built with each release, and not run |
| Windows 10 22H2 | Yes, while Microsoft updates its WebView2: until at least October 2028 | No |
| Windows Server 2019, 2022 and 2025 | Yes | Windows Server 2025, which CI runs on each change |
| Windows Server 2016, and the LTSC editions of Windows 10 and 11 | Should work | No |

### WebView2

The runtime shows a desk's windows with WebView2, the engine of Microsoft Edge, which Windows 11
has and keeps up to date. From 0.1.0-rc.1 it needs **WebView2 120.0.2210.55 or later**, the first
with every part of WebView2 that the runtime uses. Where WebView2 is older, or not there, the runtime opens no desk
and says why, with where to get WebView2: in a dialog, on its error output, and in its log, so
that it is in the [diagnostics](telemetry.md#diagnostics) too. A desk started with `--headless`
shows no window, and needs no WebView2. `qordia doctor` checks the same minimum.

WebView2 keeps itself up to date, far above the minimum. How to hold its updates back, roll it
back, or give the runtime a version of your own is under [WebView2](deploy.md#webview2) on the
page about installing Qordia.

Each week, CI runs the runtime on the WebView2 of Edge's Beta and Dev channels, which reach Stable
some weeks later: the check of the minimum, a desk's windows, and the
[FDC3 conformance suite](conformance.md) (`.github/workflows/webview2.yml`). So a change of
WebView2 that would break desks shows before your users have it.

## macOS

Qordia for macOS is a beta. It needs macOS 14 Sonoma or later, on Apple silicon or Intel: the
runtime is one universal program. Its windows use the system's own WebKit, which comes with macOS.
It is built and its tests run on CI's macOS on each change; nobody has used a desk on a Mac yet.

## Linux

The runtime is built for Linux on x64 with each release, and is not tested: try it, and expect
gaps.

## Node.js

The [CLI](cli.md), the SDKs and the [storage service](storage-server.md) need Node.js 22 or later,
on any system Node.js runs on. The CLI downloads the runtime only on Node.js 22.21 or later, or
24.5 or later, which go through the computer's proxy and trust its certificate authorities.
