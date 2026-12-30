# Micro-frontends on the desktop

Micro-frontends split a product into apps that separate teams build and release by themselves. In a
browser, a shell page loads them and joins them up. On a Qordia desk each one is an app in a native
window of its own, and the desk is the shell, so you do not write one.

## What each team keeps

- **Its framework and its build.** The desk opens a web address, or a folder of static files. It does not
  care whether React, Vue, Svelte or plain JavaScript is behind it, or which version.
- **Its releases.** A team puts a new version at its app's address, and desks have it the next time the app
  loads. The other apps, the desk and Qordia stay as they are.
- **Its data.** Each app has its own cookies and storage, which no other app can read, unless the
  manifest puts them in [one session](data-protection.md#apps-are-apart).

## What they share

| In a browser, the shell needs | On a desk |
|---|---|
| A way to find and load each app | A list in [`qordia.json`](manifest.md) |
| Events or a store that all of them agree on | Channels and intents of [FDC3 3.0](fdc3.md), an open standard |
| One sign-in | The desk signs the user in, and [apps ask it for tokens](platform.md#who-signed-in) |
| A place for state | [State and layouts](save-state.md), on the computer or in your own database |
| One look | [The desk's theme](theming.md), as CSS custom properties in each app's pages |
| Navigation, notifications, settings | [Modules](modules.md) that come with it, which you can replace |

## Two teams, one desk

Each app has an entry in the manifest, and a workspace opens them together:

```json
{
  "$schema": "https://qordia.app/schemas/platform-manifest.v1.json",
  "platform": {
    "id": "acme-support", "name": "Acme Support", "startWorkspace": "support"
  },
  "apps": [
    { "appId": "customers", "title": "Customers", "type": "web",
      "details": { "url": "https://customers.acme.example" } },
    { "appId": "orders", "title": "Orders", "type": "web",
      "details": { "url": "https://orders.acme.example" } }
  ],
  "workspaces": [
    { "id": "support", "title": "Support",
      "apps": [{ "appId": "customers" }, { "appId": "orders" }] }
  ]
}
```

That is enough to open both. To have the orders follow the customer, the team of each adds a few lines.
The page has `window.fdc3` already, so there is nothing to install:

```js
// Customers
await fdc3.joinUserChannel('fdc3.channel.1');
await fdc3.broadcast({
  type: 'fdc3.contact',
  name: 'Ada Diaz',
  id: { email: 'ada@example.com' },
});

// Orders
await fdc3.joinUserChannel('fdc3.channel.1');
await fdc3.addContextListener('fdc3.contact', (customer) => {
  showOrders(customer.id.email);
});
```

Neither app knows the other's address or its code. A third that listens for `fdc3.contact` joins in
without a change to these two.

## When a shell page fits better

Each app of the desk has a page of its own. Parts that have to sit in one page, such as a form and the summary
beside it, belong to one app. Join them in the browser as you do today, with module federation or
single-spa, and put the page they make on the desk.

To see several apps at once, or one at a time in the same place, users [snap their windows together or
make them tabs of one](windows.md), on Windows. Each stays an app of its own, on its own address.

If your parts run in a desktop container already, [move them to Qordia](moving-to-qordia.md) says what changes.
