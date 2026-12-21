// `pnpm test:storage`: each provider against its real database, and the conformance suite against
// each storage service, whose audit records it then reads on stdout, on databases in Docker, and
// against the sample service in Python, with tokens of a sign-in provider on this computer. On each
// database it also runs the Node service's `prune` and `erase`. With `QORDIA_TEST_STORAGE_IMAGE`
// naming an image of the Node service, on Linux, it runs the suite on that image too, on each
// database.
// `node tools/storage/run.mjs @qordia/storage-s3` tests only the providers named, and `python` the
// sample, which needs no Docker.
import { deepEqual, equal, ok } from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { once } from 'node:events';
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';

import { toSegment } from '@qordia/protocol/storage';
import { testIssuer } from '@qordia/storage-conformance';
import { checkProvider, namespace, userKey } from '@qordia/storage-provider-kit';

import { poll } from '../runtime/devtools.mjs';
import { freePort, run, venv } from '../runtime/programs.mjs';
import { DATABASES, createProvider, startDatabase } from './databases.mjs';

const AUDIENCE = 'qordia.state';
const TARGET = process.env['CARGO_TARGET_DIR'] ?? 'target';
const RUST = `${TARGET}/debug/qordia-state-server${process.platform === 'win32' ? '.exe' : ''}`;
const SERVER = 'packages/storage-server/dist/main.js';
const SAMPLE = 'examples/storage-python';
const IMAGE = process.env['QORDIA_TEST_STORAGE_IMAGE'];
const VENV = `${TARGET}/storage-python/venv`;
/** How long a service may take to start, and to answer, in ms. */
const START = 60_000;
const ANSWER = 30_000;
/** @typedef {{ name: string, url: string, stop: () => void, lines: string[] }} Service */
/** @typedef {import('./databases.mjs').Env} Env */
/** @typedef {import('./databases.mjs').Database} Database */
/** @typedef {import('../runtime/audit.mjs').AuditRecord} AuditRecord */

const named = process.argv.slice(2);
const chosen = DATABASES.filter(({ provider }) => named.length === 0 || named.includes(provider));
const withPython = named.length === 0 || named.includes('python');
if (chosen.length === 0 && !withPython)
  throw new Error(`no provider is named ${named.join(' or ')}`);
if (chosen.some(({ rust }) => rust)) run('cargo', ['build', '-p', 'qordia-state-server'], '.');
const issuer = await testIssuer();
const desks = mkdtempSync(join(tmpdir(), 'qordia-desks-'));
// For the image's user too.
chmodSync(desks, 0o755);
mkdirSync(join(desks, 'trading'));
writeFileSync(join(desks, 'trading', 'qordia.json'), JSON.stringify(manifest()));
/** @type {string[]} */
const failures = [];
try {
  for (const database of chosen) {
    await report(`the tests on ${database.provider}`, () => test(database));
  }
  if (withPython) await report('conformance of the Python sample', testPython);
} finally {
  await issuer.close();
  rmSync(desks, { recursive: true });
}
console.log(
  failures.length === 0 ? '\nEverything passed.' : `\nFailed:\n  ${failures.join('\n  ')}`,
);
process.exitCode = failures.length === 0 ? 0 : 1;

/** The manifest of a desk with a role, and one that may write the team's documents. */
function manifest() {
  const grants = { trader: ['g-traders'], 'desk-team': ['g-desk-team'] };
  return {
    platform: { id: 'trading', name: 'Trading' },
    auth: {
      issuer: issuer.issuer,
      clientId: 'desk',
      roles: { grants, admins: ['desk-team'] },
    },
    apps: [],
  };
}

/**
 * Runs `checkProvider` on the provider of `database`, then the suite on the Node service with it,
 * which loads it by name, and on the Rust service, which then shares the database, if it has one.
 * @param {Database} database
 */
async function test(database) {
  const { provider, rust } = database;
  const { env, stop } = await startDatabase(database);
  /** @type {Service[]} */
  const services = [];
  try {
    await report(`checkProvider of ${provider}`, () =>
      checkProvider(() => createProvider(provider, env)),
    );
    const node = { QORDIA_STORAGE_PROVIDER: provider, ...env };
    services.push(await start(`the Node service on ${provider}`, process.execPath, [SERVER], node));
    if (rust) services.push(await start('the Rust service', RUST, [], env));
    for (const service of services) {
      await report(`conformance of ${service.name}`, () => conform(service));
      await report(`the audit records of ${service.name}`, () => audited(service));
      await report(`prune and erase for ${service.name}`, () => deletes(service, provider, env));
    }
    const [a, b] = services;
    if (a && b) await report(`${a.name} and ${b.name} share a database`, () => shared(a, b));
    if (IMAGE !== undefined) {
      await report(`conformance of the image on ${provider}`, () =>
        testImage(IMAGE, provider, node),
      );
    }
  } finally {
    for (const service of services) {
      service.stop();
    }
    stop();
  }
}

/** Runs the suite on the sample service in Python, which keeps documents in memory. */
async function testPython() {
  const python = venv(VENV, `${SAMPLE}/requirements.txt`);
  const service = await start('the Python sample', python, [`${SAMPLE}/server.py`], {});
  try {
    await conform(service);
  } finally {
    service.stop();
  }
}

/**
 * Runs `work`, and says whether it passed.
 * @param {string} name
 * @param {() => Promise<void>} work
 */
async function report(name, work) {
  try {
    await work();
    console.log(`pass  ${name}`);
  } catch (error) {
    console.log(`FAIL  ${name}\n      ${String(error)}`);
    failures.push(name);
  }
}

/**
 * What every service is told beside its provider's settings: the issuer, where to listen, and the
 * desks.
 * @param {string} listen
 */
function told(listen) {
  return {
    QORDIA_ISSUER: issuer.issuer,
    QORDIA_AUDIENCE: AUDIENCE,
    QORDIA_LISTEN: listen,
    QORDIA_DESKS: desks,
  };
}

/**
 * Starts the service `command` with `env` and the issuer's settings, and keeps the lines it writes
 * on stdout.
 * @param {string} name
 * @param {string} command
 * @param {string[]} args
 * @param {Env} env
 * @returns {Promise<Service>}
 */
async function start(name, command, args, env) {
  const listen = `127.0.0.1:${String(await freePort())}`;
  const settings = told(listen);
  const child = spawn(command, args, {
    env: { ...process.env, ...settings, ...env },
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  /** @type {string[]} */
  const lines = [];
  createInterface({ input: child.stdout }).on('line', (line) => lines.push(line));
  const url = `http://${listen}`;
  const stop = () => {
    child.kill();
  };
  const answers = () =>
    fetch(`${url}/v1/capabilities`).then(
      ({ status }) => (status === 401 ? true : undefined),
      () => undefined,
    );
  try {
    await poll(answers, START, `${name} did not answer`);
  } catch (error) {
    stop();
    throw error;
  }
  return { name, url, stop, lines };
}

/**
 * Runs the suite on the image `image` of the Node service on `provider` with `env`, on this
 * computer's network, where the issuer and the databases are, with the desks at the same path.
 * The image runs what the Node service does: the suite checks that it holds all it needs. Ending
 * `docker` ends the container, through `--init`, and `--rm` removes it.
 * @param {string} image
 * @param {string} provider
 * @param {Env} env
 */
async function testImage(image, provider, env) {
  // Each `--env` without a value passes the variable that `start` gives `docker`.
  const passed = Object.keys({ ...told(''), ...env }).flatMap((key) => ['--env', key]);
  const volume = ['--volume', `${desks}:${desks}:ro`];
  const args = ['run', '--rm', '--init', '--network', 'host', ...passed, ...volume, image];
  const service = await start(`the image on ${provider}`, 'docker', args, env);
  try {
    await conform(service);
  } finally {
    service.stop();
  }
}

/**
 * Runs the suite's CLI against `service`, which prints each check.
 * @param {Service} service
 */
async function conform(service) {
  const bad = await issuer.badTokens('alice', AUDIENCE);
  const tokens = {
    QORDIA_TOKEN: await issuer.token('alice', AUDIENCE),
    QORDIA_OTHER_TOKEN: await issuer.token('bob', AUDIENCE),
    QORDIA_MEMBER_TOKEN: await issuer.token('carol', AUDIENCE, { groups: ['g-traders'] }),
    QORDIA_ADMIN_TOKEN: await issuer.token('dave', AUDIENCE, { groups: ['g-desk-team'] }),
  };
  const team = ['--team-desk', 'trading', '--team-role', 'trader'];
  const args = ['--url', service.url, ...team, ...bad.flatMap((it) => ['--bad-token', it])];
  const cli = 'packages/storage-conformance/dist/cli.js';
  console.log(`\nConformance of ${service.name}:`);
  // Not spawnSync, which would keep the issuer in this process from answering.
  const suite = spawn(process.execPath, [cli, ...args], {
    env: { ...process.env, ...tokens },
    stdio: 'inherit',
  });
  await once(suite, 'exit');
  equal(suite.exitCode, 0, 'a check failed');
}

/**
 * The audit records that `service` wrote on stdout as the suite ran: of writes, deletes and
 * refusals, nothing but records, and never a token, which as a JWT starts with `eyJ`.
 * @param {Service} service
 */
async function audited(service) {
  const wanted = ['storage.written', 'storage.deleted', 'storage.refused'];
  const all = () => {
    const types = new Set(
      service.lines.map((line) => {
        /** @type {unknown} */
        const record = JSON.parse(line);
        return /** @type {AuditRecord} */ (record).type;
      }),
    );
    return Promise.resolve(wanted.every((type) => types.has(type)) || undefined);
  };
  await poll(all, ANSWER, `records of ${wanted.join(', ')}`);
  ok(!service.lines.some((line) => line.includes('eyJ')), 'a token is on stdout');
}

/**
 * Writes through `a`, then reads and replaces through `b`, and reads that through `a`.
 * @param {Service} a
 * @param {Service} b
 */
async function shared(a, b) {
  const authorization = `Bearer ${await issuer.token('carol', AUDIENCE)}`;
  const at = (/** @type {Service} */ { url }) =>
    `${url}/v1/${toSegment('shared')}/user/state/${toSegment('k')}`;
  /** @param {Service} service @param {Env} headers @param {unknown} value */
  const put = async (service, headers, value) => {
    const answer = await fetch(at(service), {
      method: 'PUT',
      headers: { authorization, ...headers },
      body: JSON.stringify({ revision: { at: 1, by: 'shared' }, value }),
      signal: AbortSignal.timeout(ANSWER),
    });
    equal(answer.status, 204, `${service.name} refused a write`);
    return answer.headers.get('etag');
  };
  /** @param {Service} service */
  const read = async (service) => {
    const answer = await fetch(at(service), {
      headers: { authorization },
      signal: AbortSignal.timeout(ANSWER),
    });
    const { value } = /** @type {{ value: unknown }} */ (await answer.json());
    return { etag: answer.headers.get('etag'), value };
  };
  const first = await put(a, { 'if-none-match': '*' }, 'first');
  deepEqual(await read(b), { etag: first, value: 'first' });
  const second = await put(b, { 'if-match': String(first) }, 'second');
  deepEqual(await read(a), { etag: second, value: 'second' });
}

/**
 * A user writes through `service`. `prune` leaves them alone, as it reads that `service` just saw
 * them, and `erase` deletes all they have in the database of `provider`.
 * @param {Service} service
 * @param {string} provider
 * @param {Env} env
 */
async function deletes(service, provider, env) {
  const user = `who left ${service.name}`;
  const authorization = `Bearer ${await issuer.token(user, AUDIENCE)}`;
  const url = `${service.url}/v1/${toSegment('trading')}/user/state/${toSegment('k')}`;
  const ask = async (/** @type {RequestInit} */ request) => {
    const answer = await fetch(url, { ...request, signal: AbortSignal.timeout(ANSWER) });
    return answer.status;
  };
  const read = () => ask({ headers: { authorization } });
  const command = (/** @type {string[]} */ ...args) => {
    const settings = { QORDIA_STORAGE_PROVIDER: provider, QORDIA_ISSUER: issuer.issuer };
    execFileSync(process.execPath, [SERVER, ...args], {
      env: { ...process.env, ...env, ...settings },
      stdio: 'inherit',
    });
  };
  const body = JSON.stringify({ revision: { at: 1, by: 'deletes' }, value: 1 });
  const headers = { authorization, 'if-none-match': '*' };
  equal(await ask({ method: 'PUT', headers, body }), 204);

  const store = await createProvider(provider, env);
  try {
    const at = namespace('trading', { user: userKey(issuer.issuer, user) }, 'seen');
    const seen = async () => (await store.get(at, 'seen'))?.document;
    const known = `"value":"${await store.id()}"`;
    const noted = async () => (await seen())?.replaceAll(' ', '').includes(known) || undefined;
    await poll(noted, ANSWER, 'the service did not keep when it saw the user, as prune reads it');
    command('prune', '7');
    equal(await read(), 200, 'prune deleted what a user just wrote');
    command('erase', user);
    equal(await read(), 404, 'erase left the document');
    equal(await seen(), undefined, 'erase left when the user was seen');
  } finally {
    await store.close();
  }
}
