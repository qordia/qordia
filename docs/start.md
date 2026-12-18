# Build and run a desk

A desk needs only [Node.js](https://nodejs.org) 22.21 or later, or 24.5 or later. You compile
nothing: the CLI installs the signed Qordia runtime from npm, or downloads it, and checks its
signature before it runs it. On Windows, the desk's windows need WebView2, which Windows 11 has.

## Make a desk

```sh
npx create-qordia my-desk
cd my-desk
npm run dev
```

Two apps open, a watchlist and its details. Click an instrument in the watchlist, and the details
show it: the two talk over an FDC3 channel. Change an app's code, and its window reloads.
`--template vue`, `svelte` or `vanilla` makes the apps in another framework.

Then add to it:

```sh
npx qordia add app blotter
npx qordia add module channel-log
npx qordia add extension pricer --node
```

`qordia validate` checks the desk as the runtime would, `npm start` opens it as its users see it,
and `npm run package` writes it for a web server or, with `-- --installer`, an installer. See
[the qordia CLI](cli.md) for every command, and `qordia doctor` if something does not work.

## From source

To work on Qordia itself, build the runtime from source. The first build takes a while.

You need, beside Node.js:

- [pnpm](https://pnpm.io) 11.
- [Rust](https://rustup.rs). It installs the version the repository asks for by itself.
- What Tauri needs on Windows: the Microsoft C++ Build Tools and WebView2, which Windows 11 has. See
  [Tauri's prerequisites](https://tauri.app/start/prerequisites/).
- [Strawberry Perl](https://strawberryperl.com), to build the library that encrypts a desk's file. In
  Git Bash, also set `OPENSSL_SRC_PERL=C:/Strawberry/perl/bin/perl.exe`, as it finds a Perl of its own
  first, which does not work here.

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

### A desk of your own, on a runtime from source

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
