/** The code on the home page. */
import type { Context } from '@finos/fdc3-context';

/** A whole module, in a file of its own so that the tools check it. */
export { default as MODULE } from './module.figure?raw';

/** A complete manifest, in parts with a note beside each. */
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

/** The call that says `context`, which the first window of the demo makes with each click. */
export function saying({ type, name = '', id = {} }: Context): string {
  const ids = Object.entries(id).map(([key, value]) => `${key}: '${String(value)}'`);
  return `await fdc3.broadcast({
  type: '${type}',
  name: '${name}',
  id: { ${ids.join(', ')} },
});`;
}

/** The call that hears contexts of `type`, which the demo's other windows made as they opened. */
export const hearing = (type: string): string => `await fdc3.addContextListener(
  '${type}',
  ({ name }) => show(name),
);`;

/** What the runtime says when policy stops a desk. */
export const REFUSED = `machine policy, AllowedManifestUrls: it does not allow the desk at https://desks.example.org/qordia.json, and it is not signed
  fix: ask IT to allow it, or sign it with a key in ManifestSigningKeys (\`qordia manifest sign\`)`;
