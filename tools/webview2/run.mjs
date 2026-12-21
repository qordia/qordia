// `pnpm test:webview2`: runs the real runtime on a desk where its WebView2 will not do, and checks
// that it opens no desk and says why, on stderr and in its log: first with a minimum above any
// WebView2 there is (`QORDIA_TEST_WEBVIEW2_MINIMUM`, which only a debug build reads), then with
// none to be found, as `WEBVIEW2_BROWSER_EXECUTABLE_FOLDER`, or its policy on CI, names an empty
// folder. Given a channel, `beta` or `dev`, it checks too that the runtime found WebView2 of that
// channel. Windows only. See docs/platforms.md.
import { equal, ok } from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { logFiles } from '../runtime/audit.mjs';
import { RUNTIME, build, testApp, webview2Policy, writeDesk } from '../runtime/launch.mjs';

const DIR = resolve('target/webview2');
const MINIMUM = '9999.0.0.0';
const channel = process.argv[2];

build();
const manifest = { platform: { id: 'webview2-test', name: 'WebView2' }, apps: [testApp('one')] };
const desk = writeDesk(DIR, manifest);

const old = refused(
  { QORDIA_TEST_WEBVIEW2_MINIMUM: MINIMUM },
  / WebView2 (.+) is on this computer, and Qordia needs (\S+) or later to show the desk's windows: update it from https:\/\//,
);
const [, found = '', minimum] = old;
equal(minimum, MINIMUM);
if (channel !== undefined) {
  ok(
    found.toLowerCase().endsWith(` ${channel}`),
    `WebView2 ${found} is not of its ${channel} channel`,
  );
}
const none = join(DIR, 'none');
mkdirSync(none, { recursive: true });
webview2Policy('BrowserExecutableFolder', none);
try {
  refused(
    { WEBVIEW2_BROWSER_EXECUTABLE_FOLDER: none },
    / WebView2 cannot be found, and Qordia needs \S+ or later to show the desk's windows: install its Evergreen Runtime from https:\/\//,
  );
} finally {
  webview2Policy('BrowserExecutableFolder');
}
console.log(
  `WebView2: ${found} below ${MINIMUM}, and none at all, are refused, and the runtime says why.`,
);

/**
 * Runs the runtime on the desk with `env`, and checks that it exits with 1 and says `why`, on
 * stderr and in its log. Returns what `why` matched on stderr.
 * @param {Record<string, string>} env
 * @param {RegExp} why
 */
function refused(env, why) {
  const ran = spawnSync(RUNTIME, ['--manifest', desk], {
    env: { ...process.env, ...env },
    encoding: 'utf8',
    timeout: 60_000,
  });
  equal(ran.status, 1, `the runtime opened no desk: ${ran.stderr}`);
  const said = why.exec(ran.stderr);
  ok(said, `the runtime said why: ${ran.stderr}`);
  const [log] = logFiles(ran.pid);
  ok(log !== undefined, `the run ${String(ran.pid)} has a log`);
  const logged = readFileSync(log, 'utf8');
  ok(logged.includes(`cannot start:${said[0]}`), logged);
  return said;
}
