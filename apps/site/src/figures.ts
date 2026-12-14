/** The code on the home page. */

/** Fig. 5: a whole module, in a file of its own so that the tools check it. */
export { default as MODULE } from './module.figure?raw';

/** Fig. 1: a complete manifest, in parts with a note beside each. */
export const MANIFEST = [
  {
    code: `{
  "platform": {
    "id": "acme-support",
    "name": "Acme Support",
    "startWorkspace": "support"
  },`,
    note: 'What the desk is called, and what opens when it starts.',
  },
  {
    code: `  "apps": [
    { "appId": "customers",
      "title": "Customers",
      "type": "web",
      "details": {
        "url": "customers/index.html"
      } },`,
    note: 'An app can be a folder of files next to this one.',
  },
  {
    code: `    { "appId": "orders",
      "title": "Orders",
      "type": "web",
      "details": {
        "url": "https://orders.example"
      } }
  ],`,
    note: 'Or a web app you already run, at its own address.',
  },
  {
    code: `  "workspaces": [
    { "id": "support",
      "title": "Support",
      "apps": [
        { "appId": "customers" },
        { "appId": "orders" } ] }
  ]
}`,
    note: 'These two open together.',
  },
];

/** Fig. 2: an app that says which customer is picked. */
export const BROADCAST = `await fdc3.joinUserChannel(
  'fdc3.channel.1');

row.addEventListener('click', () =>
  fdc3.broadcast({
    type: 'fdc3.organization',
    id: { crm: row.id },
  }));`;

/** Fig. 3: an app in React that shows the customer. */
export const LISTEN = `import { useFdc3Context }
  from '@qordia/react';

await fdc3.joinUserChannel(
  'fdc3.channel.1');

function Orders() {
  const shared = useFdc3Context(
    'fdc3.organization');
  return <List customer={
    shared?.context.id?.crm} />;
}`;

/** Fig. 4: what the runtime says when policy stops a desk. */
export const REFUSED = `machine policy, AllowedManifestUrls: it does not allow the desk at https://desks.example.org/qordia.json, and it is not signed
  fix: ask IT to allow it, or sign it with a key in ManifestSigningKeys (\`qordia manifest sign\`)`;
