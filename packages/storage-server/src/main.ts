#!/usr/bin/env node
// `qordia-storage-server`: the storage service, and the commands that delete what users left in its
// database, with their settings from the environment. See docs/storage-server.md.
import { readFileSync } from 'node:fs';

import type { StorageProvider } from '@qordia/storage-provider-kit';

import { loadDesks } from './desks';
import { loadProvider } from './load';
import { type Deleted, erase, prune } from './retention';
import { createStorageServer } from './server';

/** How long the server waits for its requests when it is told to stop, in ms. */
const DRAIN = 10_000;

/** The fewest days that `prune` takes, as the service only knows to a day or two who was there. */
const FEWEST = 7;

const USAGE = `qordia-storage-server               serves
qordia-storage-server prune <days>  deletes the documents of users not seen for the days
qordia-storage-server erase <sub>   deletes all the documents of one user`;

function fail(why: string): never {
  console.error(why);
  process.exit(2);
}

function setting(name: string): string {
  const value = process.env[name];
  return value === undefined || value === '' ? fail(`${name} is not set`) : value;
}

/** The host and port in `listen`, such as `127.0.0.1:8787` or `[::]:8787`. */
function address(listen: string) {
  let url: URL | undefined;
  try {
    // Of no scheme with a default port, which `URL` would leave out.
    url = new URL(`tcp://${listen}`);
  } catch {
    url = undefined;
  }
  if (!url?.hostname || !url.port) fail(`QORDIA_LISTEN is no host and port: ${listen}`);
  return { host: url.hostname.replace(/^\[|\]$/g, ''), port: Number(url.port) };
}

/** The certificate and key to serve HTTPS with, if both are set. */
function tls() {
  const [cert, key] = [process.env['QORDIA_TLS_CERT'], process.env['QORDIA_TLS_KEY']];
  if (!cert && !key) return {};
  if (!cert || !key) fail('QORDIA_TLS_CERT and QORDIA_TLS_KEY go together');
  return { tls: { cert: readFileSync(cert, 'utf8'), key: readFileSync(key, 'utf8') } };
}

/** The roles of the desks whose manifests are in `QORDIA_DESKS`, if it is set. */
function desks(issuer: string) {
  const folder = process.env['QORDIA_DESKS'];
  if (!folder) return {};
  try {
    return { desks: loadDesks(folder, issuer) };
  } catch (error) {
    return fail(`QORDIA_DESKS: ${error instanceof Error ? error.message : String(error)}`);
  }
}

/** Serves until it is told to stop. */
async function serve() {
  const issuer = setting('QORDIA_ISSUER');
  const roles = desks(issuer);
  const provider = await loadProvider(setting('QORDIA_STORAGE_PROVIDER'), process.env);
  const server = createStorageServer({
    provider,
    issuer,
    ...roles,
    audience: setting('QORDIA_AUDIENCE'),
    ...(process.env['QORDIA_JWKS_URL'] ? { keys: process.env['QORDIA_JWKS_URL'] } : {}),
    ...tls(),
  });
  const listen = process.env['QORDIA_LISTEN'] ?? '127.0.0.1:8787';
  const { host, port } = address(listen);
  server.listen(port, host, () => {
    console.error(`listening on ${listen}`);
  });
  // Requests under way finish. Streams of changes never do, so they end after a while, and their desks
  // connect again, to another replica.
  for (const signal of ['SIGINT', 'SIGTERM'] as const) {
    process.once(signal, () => {
      server.close(() => void provider.close());
      server.closeIdleConnections();
      setTimeout(() => {
        server.closeAllConnections();
      }, DRAIN).unref();
    });
  }
}

/** Does `work`, which deletes, on the provider's documents, and says how much that was, or why not. */
async function deleting(work: (provider: StorageProvider) => Promise<Deleted>) {
  const provider = await loadProvider(setting('QORDIA_STORAGE_PROVIDER'), process.env);
  try {
    const { documents, users } = await work(provider);
    console.error(`deleted ${String(documents)} documents of ${String(users)} users of desks`);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  } finally {
    await provider.close();
  }
}

/** Deletes the documents of users not seen for as many days as `text` says. */
async function pruneAfter(text = '') {
  const days = /^[0-9]{1,5}$/.test(text) ? Number(text) : 0;
  if (days < FEWEST) fail(`prune needs the days, at least ${String(FEWEST)}: prune 400`);
  await deleting((provider) => prune(provider, days));
}

/** Deletes all the documents of the user `subject` of the sign-in provider. */
async function eraseUser(subject = '') {
  if (subject === '') fail("erase needs the user's id at the sign-in provider (`sub`)");
  const issuer = setting('QORDIA_ISSUER');
  await deleting((provider) => erase(provider, issuer, subject));
}

const [command, argument, ...rest] = process.argv.slice(2);
if (rest.length > 0) fail(USAGE);
if (command === undefined) await serve();
else if (command === 'prune') await pruneAfter(argument);
else if (command === 'erase') await eraseUser(argument);
else fail(USAGE);
