// `pnpm test:network`: the desk on a bank's network (ADR 0012), in the real runtime. Its state
// service is behind a TLS front with a certificate from a CA that only the computer's policy
// (`CustomCAs`) trusts, and wants a client certificate, which the desk takes from the user's store
// (`ClientCertificateIssuers`). Without either setting, nothing reaches the service. Then the desk
// reaches it through a proxy that signs the Windows user in, which leaves TLS end to end.
// Last, it signs in, saves, and has an agent ask a model through mitmproxy, which wants a password and
// inspects TLS with a CA that only `CustomCAs` trusts, or in CI the computer's store. Without the CA or the password, it
// gets nowhere. Where the logon cannot hold a key in the user's store, as on the CI runner, the
// checks with a client certificate do not run, and it says so. Windows only, with Python on the
// PATH for the proxies (`proxies.mjs`).
import { deepEqual, equal, ok } from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { resolve } from 'node:path';

import { MemoryProvider } from '@qordia/storage-provider-kit';

import { HALVES, serveModels } from '../agents/models.mjs';
import { call, closed, evaluate, openApp, page, poll } from '../runtime/devtools.mjs';
import {
  build,
  drive,
  forget,
  notRun,
  signedInDesk,
  testApp,
  testPolicy,
  writeDesk,
} from '../runtime/launch.mjs';
import { powershell, stopAll } from '../runtime/programs.mjs';
import { SIGN_IN_PAGE, clickSignIn, serveSignIn } from '../sign-in/serve.mjs';
import { signIn } from '../sign-in/user.mjs';
import { serveState } from '../state/service.mjs';
import { makeCertificates } from './certificates.mjs';
import { serveFront } from './front.mjs';
import { serveInspector, serveWindowsProxy } from './proxies.mjs';

const DIR = 'target/network';
const LOG = `${DIR}/runtime.log`;
const ID = 'network-test';
/** How long a desk that cannot reach the service is given to try, in ms. */
const TRIED = 15_000;
/** The names of the provider, the service and the model, which only the proxies know. */
const IDP = 'idp.qordia.test';
const MODEL = 'model.qordia.test';
const STATE = 'state.qordia.test';
/** The checks that need a client certificate, whose key is in the user's store. */
const CLIENT_CHECKS =
  "the client certificate from the user's store, the refusal without ClientCertificateIssuers, and the proxy that signs the Windows user in";

/** @typedef {Awaited<ReturnType<typeof serveModels>>} Models */
/** @typedef {{ desk: string, env: Record<string, string> }} Run a desk, and what it runs with */

build();
mkdirSync(DIR, { recursive: true });
const certificates = makeCertificates(DIR);
/**
 * What to stop at the end, the last started first.
 * @type {(() => unknown)[]}
 */
const stops = [certificates.remove];
try {
  const signing = await serveSignIn((url) => signIn(url, 'alice'));
  stops.unshift(signing.close);
  const service = await serveState(new MemoryProvider(), signing.issuer);
  stops.unshift(() => {
    service.close();
  });
  const front = await serveFront(certificates, service.url);
  stops.unshift(front.close);
  /**
   * Runs `desk` with `env`, and `policy` as the computer's. The user clicks sign in, then `test`
   * runs.
   * @param {Run} run
   * @param {object} policy
   * @param {(port: number) => Promise<unknown>} test
   */
  const attempt = async ({ desk, env }, policy, test) => {
    const policed = testPolicy(DIR, 'network', policy);
    forget(ID);
    const clicked = async (/** @type {number} */ port) => {
      await clickSignIn(await page(port, SIGN_IN_PAGE, 60_000));
      await test(port);
    };
    await drive(desk, LOG, clicked, { ...env, ...policed });
  };
  /**
   * Runs `desk` as `attempt` does, and saves `value` to its service.
   * @param {Run} run
   * @param {object} policy
   * @param {string} value
   * @param {(port: number) => Promise<void>} [after]
   */
  const save = (run, policy, value, after) =>
    attempt(run, policy, async (port) => {
      const chart = await openApp(port, 'app-chart');
      await call(chart, 'set_state', { key: 'probe', value });
      await after?.(port);
      // So that the next run signs in again.
      await call(chart, 'sign_out');
      await closed(port, '//app-', 10_000);
    });
  /** Waits until the front refuses the desk, which tries to save as soon as it can. */
  const refused = async () => {
    front.refused.length = 0;
    const seen = () => Promise.resolve(front.refused.length > 0 || undefined);
    await poll(seen, TRIED, 'the desk did not try to reach the service');
  };
  const trusted = [certificates.caDer];
  const issuers = [certificates.caName];
  const direct = {
    desk: writeDesk(`${DIR}/direct`, manifest(front.url, signing.issuer)),
    env: signing.env,
  };

  await save(direct, { ClientCertificateIssuers: issuers }, 'no-ca', refused);
  ok(!(await service.has('"no-ca"')), 'the desk trusted a CA it was not given');
  console.log(`Without CustomCAs, refused: passed (${reason(front.refused)}).`);

  const { clientName } = certificates;
  if (clientName !== undefined) {
    await save(direct, { CustomCAs: trusted, ClientCertificateIssuers: issuers }, 'mtls', () =>
      service.arrives('"mtls"'),
    );
    // The CA's certificate is in the store too, with its key, and expires last: it is not one.
    deepEqual(new Set(front.clients), new Set([clientName]));
    console.log('A client certificate from the store: passed.');

    await save(direct, { CustomCAs: trusted }, 'no-client-certificate', refused);
    ok(
      !(await service.has('"no-client-certificate"')),
      'the front let a desk in without a certificate',
    );
    console.log(`Without ClientCertificateIssuers, refused: passed (${reason(front.refused)}).`);

    const windows = await serveWindowsProxy({ [STATE]: port(front.url) });
    stops.unshift(windows.stop);
    const signedIn = {
      desk: writeDesk(`${DIR}/signed-in`, manifest(`https://${STATE}`, signing.issuer)),
      env: { ...signing.env, HTTPS_PROXY: windows.url },
    };
    const both = { CustomCAs: trusted, ClientCertificateIssuers: issuers };
    await save(signedIn, both, 'signed-in', () => service.arrives('"signed-in"'));
    const tunnel = `tunnel to ${STATE}:443 for a user signed in with Negotiate`;
    ok(
      windows.lines.includes(tunnel),
      `the desk did not sign in to the proxy:\n${windows.lines.join('\n')}`,
    );
    console.log('Through a proxy that signs the Windows user in, with mTLS: passed.');
  }

  const named = await serveSignIn((url) => signIn(url, 'alice'), { named: `https://${IDP}` });
  stops.unshift(named.close);
  const behind = await serveState(new MemoryProvider(), named.issuer, {
    keys: `${named.address}/jwks`,
  });
  stops.unshift(() => {
    behind.close();
  });
  const models = await serveModels();
  stops.unshift(models.close);
  const routes = {
    [IDP]: port(named.address),
    [STATE]: port(behind.url),
    [MODEL]: port(models.url),
  };
  const inspector = await serveInspector(resolve(DIR, 'mitmproxy'), routes);
  stops.unshift(inspector.stop);
  const inspected = {
    desk: writeDesk(`${DIR}/inspected`, withAgent(manifest(`https://${STATE}`, named.issuer))),
    env: { ...named.env, HTTPS_PROXY: inspector.url },
  };
  await save(inspected, { CustomCAs: [inspector.caDer] }, 'inspected', async (port) => {
    await behind.arrives('"inspected"');
    await askModel(port, models);
  });
  const asked = (/** @type {string} */ request) =>
    inspector.lines.some((line) => line.includes(`inspected ${request}`));
  ok(asked(`POST https://${IDP}/token`), 'the desk did not sign in through the proxy');
  ok(asked(`PUT https://${STATE}/`), 'the desk did not save through the proxy');
  ok(asked(`POST https://${MODEL}/openai/v1/`), 'the agent did not ask through the proxy');
  console.log(
    'Sign-in, state and an agent’s model through a proxy that wants a password and inspects TLS: passed.',
  );

  /** Waits until mitmproxy prints `text`, and checks that no request got through. */
  const printed = (/** @type {string} */ text) => async () => {
    const seen = () =>
      Promise.resolve(inspector.lines.some((line) => line.includes(text)) || undefined);
    await poll(seen, TRIED, `mitmproxy did not print "${text}"`);
    ok(!asked(''), `a request got through:\n${inspector.lines.join('\n')}`);
  };
  inspector.lines.length = 0;
  await attempt(inspected, {}, printed('Client TLS handshake failed'));
  console.log("Without the proxy's CA, refused: passed.");
  inspector.lines.length = 0;
  const unsigned = inspector.url.replace('user:pass@', '');
  const noPassword = { ...inspected, env: { ...named.env, HTTPS_PROXY: unsigned } };
  await attempt(noPassword, { CustomCAs: [inspector.caDer] }, printed('<< 407'));
  console.log('Without the proxy password, refused: passed.');

  if (process.env['GITHUB_ACTIONS']) {
    // The runner is an administrator, so the CA can go where IT puts it: the computer's store,
    // which the OS's checks read with no policy.
    const ca = resolve(DIR, 'mitmproxy', 'mitmproxy-ca-cert.cer');
    const store = 'Cert:\\LocalMachine\\Root';
    const added = powershell(
      `(Import-Certificate -FilePath '${ca}' -CertStoreLocation ${store}).Thumbprint`,
    );
    stops.unshift(() => powershell(`Remove-Item '${store}\\${added.trim()}'`));
    await save(inspected, {}, 'store', () => behind.arrives('"store"'));
    console.log("With the proxy's CA in the computer's store, no policy: passed.");
  }
  if (clientName === undefined) {
    notRun(
      'Network',
      `This logon cannot hold a key in the user's store, so these did not run: ${CLIENT_CHECKS}.`,
    );
  } else {
    console.log('Network: all checks passed.');
  }
} finally {
  await stopAll(stops);
}

/**
 * The port of `url`.
 * @param {string} url
 */
function port(url) {
  return Number(new URL(url).port);
}

/**
 * The reason OpenSSL gives for the first refusal, such as `tlsv1 alert unknown ca`.
 * @param {string[]} refused
 */
function reason(refused) {
  return refused[0]?.split(':')[5] ?? '';
}

/**
 * The manifest of the desk, whose user signs in at `issuer`, with its state service at `url`.
 * @param {string} url
 * @param {string} issuer
 */
function manifest(url, issuer) {
  return signedInDesk(ID, 'Network test', issuer, url);
}

/**
 * `desk` with an agent beside its app, which may ask the model.
 * @param {ReturnType<typeof manifest>} desk
 */
function withAgent(desk) {
  const url = `https://${MODEL}/openai/v1/`;
  const endpoints = [{ id: 'local', kind: 'model', url, auth: { type: 'none' } }];
  const agent = { ...testApp('analyst'), agent: { endpoints: ['local'], tools: [] } };
  const [all] = desk.workspaces;
  return {
    ...desk,
    agents: { endpoints },
    apps: [...desk.apps, agent],
    workspaces: [{ ...all, apps: [{ appId: 'chart' }, { appId: 'analyst' }] }],
  };
}

/**
 * Has the desk's agent ask the model, and checks that the whole reply comes back.
 * @param {number} port
 * @param {Models} models
 */
async function askModel(port, models) {
  const analyst = await openApp(port, 'app-analyst');
  // It joins the desk.
  await evaluate(analyst, 'fdc3.getInfo().then(() => true)');
  const url = `https://${MODEL}/openai/v1/chat/completions`;
  const request = { method: 'POST', url, headers: {}, body: Buffer.from('{}').toString('base64') };
  const sent = call(analyst, 'gateway_send', { callId: 'a', ...request });
  const seen = () => Promise.resolve(models.asked.length > 0 || undefined);
  await poll(seen, TRIED, 'nobody asked the model');
  models.finish();
  const { status } = /** @type {{ status: number }} */ (await sent);
  equal(status, 200);
  const read = async () =>
    /** @type {string | null} */ (await call(analyst, 'gateway_read', { callId: 'a' }));
  let said = '';
  for (let part = await read(); part !== null; part = await read()) {
    said += Buffer.from(part, 'base64').toString();
  }
  ok(
    HALVES.every((half) => said.includes(half)),
    said,
  );
}
