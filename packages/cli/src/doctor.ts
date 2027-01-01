/**
 * `qordia doctor`: what the CLI and the runtime need on this computer, each checked and said, with
 * the fix of what fails. Nothing of it asks for Rust.
 */
import { spawnSync } from 'node:child_process';
import tls from 'node:tls';

import { engine } from './engine';
import { answerOf } from './runtime/ask';
import { checkNode } from './runtime/fetch';
import { findRuntime } from './runtime/find';
import type { Runtime } from './runtime/resolve';
import { checkedDesk } from './validate';

/** One thing checked: what was found, and whether it is as it should be. */
export interface Finding {
  readonly ok: boolean;
  readonly text: string;
}

/** WebView2's runtime, as Edge's updater registers it, for the computer and for the user. */
const WEBVIEW2 = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
const WEBVIEW2_KEYS = [
  `HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\${WEBVIEW2}`,
  `HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\${WEBVIEW2}`,
];

/** Checks this computer, the runtime `version` and the desk's `manifest`, if there is one. */
export async function doctor(
  version: string | undefined,
  manifest: string | undefined,
): Promise<Finding[]> {
  const findings = [nodeFinding(), ...networkFindings()];
  if (process.platform === 'win32') findings.push(await webview2Finding(installedWebview2()));
  const [found, runtime] = await runtimeFinding(version);
  findings.push(found);
  if (manifest !== undefined) {
    const { problems, natives } = await checkedDesk(manifest);
    if (problems.length > 0) return [...findings, { ok: false, text: problems.join('\n') }];
    findings.push({ ok: true, text: `${manifest} has no problems.` });
    if (runtime !== undefined && natives) {
      const args = ['--check-apps', '--manifest', manifest];
      findings.push(...nativeFindings(() => answerOf(runtime.program, args, { minutes: 1 })));
    }
  }
  return findings;
}

function nodeFinding(): Finding {
  const text = `Node.js ${process.versions.node}`;
  try {
    checkNode();
    return {
      ok: true,
      text: `${text}, which downloads through a proxy and trusts this computer's CAs.`,
    };
  } catch (error) {
    return { ok: false, text: `${text}: ${(error as Error).message}.` };
  }
}

/** The proxy downloads go through, without any password, and the certificates they trust. */
function networkFindings(): Finding[] {
  const named = ['HTTPS_PROXY', 'HTTP_PROXY', 'NO_PROXY'].map((name) => {
    const value = process.env[name] ?? process.env[name.toLowerCase()];
    return value === undefined ? undefined : `${name}=${withoutPassword(value)}`;
  });
  const proxy = named.filter((value) => value !== undefined);
  const findings = [
    {
      ok: true,
      text:
        proxy.length === 0
          ? 'Downloads go to the internet directly, as no HTTPS_PROXY or HTTP_PROXY is set.'
          : `Downloads go through the proxy ${proxy.join(', ')}.`,
    },
  ];
  try {
    const system = tls.getCACertificates('system').length;
    const own = tls.getCACertificates('default').length;
    const text = `Downloads trust ${String(system)} certificate authorities of this computer, and Node.js's ${String(own)}.`;
    findings.push({ ok: true, text });
  } catch {
    // A Node.js older than 22.15 cannot list them, which its finding says.
  }
  return findings;
}

/**
 * `url`, a proxy's, without any user and password in it: whatever comes before its last `@`, after
 * its scheme if it has one, as `user:password@host` would read as a URL of the scheme `user`.
 */
function withoutPassword(url: string): string {
  const at = url.lastIndexOf('@');
  if (at === -1) return url;
  const scheme = /^[a-z][a-z0-9+.-]*:\/\//i.exec(url)?.[0] ?? '';
  return `${scheme}${url.slice(at + 1)} (with a user and password, not shown)`;
}

/** The version of WebView2 that Edge's updater installed, if it did. */
function installedWebview2(): string | undefined {
  for (const key of WEBVIEW2_KEYS) {
    const found = spawnSync('reg', ['query', key, '/v', 'pv'], { encoding: 'utf8' });
    const version = /pv\s+REG_SZ\s+(\S+)/.exec(found.stdout)?.[1];
    if (found.status === 0 && version !== undefined && version !== '0.0.0.0') return version;
  }
  return undefined;
}

/** Whether WebView2 at `version`, if installed, shows the desk's windows, as the runtime checks it. */
export async function webview2Finding(version: string | undefined): Promise<Finding> {
  const problem = (await engine()).webview2Problem(version);
  if (problem !== undefined) return { ok: false, text: problem };
  return { ok: true, text: `WebView2 ${String(version)}, which shows the desk's windows.` };
}

async function runtimeFinding(version: string | undefined): Promise<[Finding, Runtime?]> {
  try {
    const runtime = await findRuntime(version, { hashes: true });
    const text = `The Qordia runtime ${runtime.version}, its signature and every file's hash checked, in ${runtime.folder}.`;
    return [{ ok: true, text }, runtime];
  } catch (error) {
    return [{ ok: false, text: (error as Error).message }];
  }
}

/** Whether each native app of a desk can start here, as the runtime says once it is `asked`. */
export function nativeFindings(asked: () => ReturnType<typeof answerOf>): Finding[] {
  let apps: { title: string; path: string; unavailable?: string }[];
  try {
    const { status, stdout, stderr } = asked();
    if (status !== 0) throw new Error(stderr.trim() || 'it gave no answer');
    apps = JSON.parse(stdout) as typeof apps;
  } catch (error) {
    const why = (error as Error).message;
    return [{ ok: false, text: `The runtime cannot check the desk's native apps: ${why}` }];
  }
  return apps.map(({ title, path, unavailable }) =>
    unavailable === undefined
      ? { ok: true, text: `The native app ${title} can start, from ${path}.` }
      : { ok: false, text: `The native app ${title}, ${path}, cannot start: ${unavailable}.` },
  );
}
