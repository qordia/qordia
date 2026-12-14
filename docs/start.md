# Build and run a desk

There is no installer yet, so you build Qordia from source. The first build compiles the runtime,
which takes a while. After that, a desk is only a file and some web pages.

## What you need

- Windows 11.
- [Node.js](https://nodejs.org) 22 or later, and [pnpm](https://pnpm.io) 11.
- [Rust](https://rustup.rs). It installs the version the repository asks for by itself.
- What Tauri needs on Windows: the Microsoft C++ Build Tools and WebView2, which Windows 11 has. See
  [Tauri's prerequisites](https://tauri.app/start/prerequisites/).
- [Strawberry Perl](https://strawberryperl.com), to build the library that encrypts a desk's file. In
  Git Bash, also set `OPENSSL_SRC_PERL=C:/Strawberry/perl/bin/perl.exe`, as it finds a Perl of its own
  first, which does not work here.

## Run the example desk

```sh
git clone https://github.com/qordia/qordia.git
cd qordia
pnpm install
pnpm dev
```

A blotter and a chart open, with the dock. Click a trade in the blotter, and the chart turns to it.
Press a trade's **Chart** button, and the desk asks whether the chart or the price ladder should
open it.

To see a channel at work, click the red dot beside the chart in the dock, pick channel 2, and
click another trade. The chart stays where it is. Put it back on channel 1, and it follows the
blotter again.

## Make your own

Put this in a folder as `qordia.json`, beside a folder `customers` with an `index.html` in it:

```json
{
  "$schema": "https://qordia.app/schemas/platform-manifest.v1.json",
  "platform": {
    "id": "acme-support",
    "name": "Acme Support",
    "startWorkspace": "support"
  },
  "apps": [
    { "appId": "customers", "title": "Customers", "type": "web",
      "details": { "url": "customers/index.html" } },
    { "appId": "orders", "title": "Orders", "type": "web",
      "details": { "url": "https://orders.example" } }
  ],
  "workspaces": [
    { "id": "support", "title": "Support",
      "apps": [{ "appId": "customers" }, { "appId": "orders" }] }
  ]
}
```

Stop the example desk with Ctrl+C, since Windows cannot replace a program that runs. Build the
runtime once, then give it the file:

```sh
pnpm --filter @qordia/shell tauri build --debug --no-bundle
target/debug/qordia-shell --dev --manifest C:/desks/support/qordia.json
```

`--dev` adds the inspector, which shows every message between the apps. If the manifest has a
mistake, the runtime says where it is and how to fix it.

Next, read [the desk manifest](manifest.md) for every field, and [FDC3 3.0 in Qordia](fdc3.md) to
have your apps talk.
