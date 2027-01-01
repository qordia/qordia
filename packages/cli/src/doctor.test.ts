import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { afterEach, describe, expect, it, vi } from 'vitest';

import { newFolders, plainDesk } from './desk.fixture';
import { doctor, nativeFindings, webview2Finding } from './doctor';
import { answerOf } from './runtime/ask';

const newFolder = newFolders('doctor');
afterEach(() => {
  vi.unstubAllEnvs();
});

/** A cache of its own, and a mirror with nothing in it, so that no runtime is found. */
function noRuntime(): void {
  const cache = newFolder();
  vi.stubEnv('QORDIA_CACHE_DIR', cache);
  vi.stubEnv('QORDIA_RUNTIME_MIRROR', pathToFileURL(join(cache, 'nowhere')).href);
}

/** What `qordia doctor` says, with no desk. */
async function said(): Promise<string> {
  return (await doctor('0.0.1', undefined)).map((finding) => finding.text).join('\n');
}

describe('qordia doctor', () => {
  it('says whether WebView2 is new enough, as the runtime checks it', async () => {
    expect(await webview2Finding('131.0.2903.70')).toEqual({
      ok: true,
      text: "WebView2 131.0.2903.70, which shows the desk's windows.",
    });
    const old = await webview2Finding('110.0.1587.41');
    expect(old.ok).toBe(false);
    expect(old.text).toMatch(/^WebView2 110\.0\.1587\.41 is on this computer, and Qordia needs /);
    const none = await webview2Finding(undefined);
    expect(none.ok).toBe(false);
    expect(none.text).toMatch(/^WebView2 cannot be found, /);
  });

  it("says the proxy downloads go through, never its password, and the runtime's problem", async () => {
    vi.stubEnv('HTTPS_PROXY', 'http://me:secret@proxy.acme.example:8080');
    vi.stubEnv('HTTP_PROXY', 'me:secret@proxy.acme.example:8080');
    vi.stubEnv('NO_PROXY', '.acme.example');
    noRuntime();
    const findings = await doctor('0.0.1', undefined);
    const text = findings.map((finding) => finding.text).join('\n');
    expect(text).toContain('HTTPS_PROXY=http://proxy.acme.example:8080 (with a user and password');
    expect(text).toContain('HTTP_PROXY=proxy.acme.example:8080 (with a user and password');
    expect(text).toContain('NO_PROXY=.acme.example');
    expect(text).not.toContain('secret');
    expect(findings.at(-1)?.ok).toBe(false);
  });

  it('says when downloads go to the internet directly, or through a proxy named in lower case', async () => {
    for (const name of [
      'HTTPS_PROXY',
      'HTTP_PROXY',
      'NO_PROXY',
      'https_proxy',
      'http_proxy',
      'no_proxy',
    ]) {
      vi.stubEnv(name, undefined);
    }
    noRuntime();
    expect(await said()).toContain('Downloads go to the internet directly');
    // Read as HTTPS_PROXY too on Windows, where the environment ignores case.
    vi.stubEnv('https_proxy', 'proxy.acme.example:8080');
    expect(await said()).toContain(
      'Downloads go through the proxy HTTPS_PROXY=proxy.acme.example:8080.',
    );
  });

  it("checks the desk's manifest, if there is one", async () => {
    noRuntime();
    const good = plainDesk(newFolder());
    expect((await doctor('0.0.1', good)).at(-1)).toEqual({
      ok: true,
      text: `${good} has no problems.`,
    });
    const bad = plainDesk(newFolder(), ',\n  "nonsense": 1');
    expect((await doctor('0.0.1', bad)).at(-1)?.ok).toBe(false);
  });
});

describe('qordia doctor on native apps', () => {
  it('says of each whether the runtime can start it, or that it cannot tell', () => {
    const apps = [
      { appId: 'excel', title: 'Excel', path: String.raw`C:\Office\excel.exe` },
      { appId: 'risk', title: 'Risk', path: 'risk.exe', unavailable: 'it is not there' },
    ];
    const said = { status: 0, stdout: `${JSON.stringify(apps)}\n`, stderr: '' };
    expect(nativeFindings(() => said)).toEqual([
      { ok: true, text: String.raw`The native app Excel can start, from C:\Office\excel.exe.` },
      { ok: false, text: 'The native app Risk, risk.exe, cannot start: it is not there.' },
    ]);
    const failed = { status: 1, stdout: '', stderr: 'qordia: no policy\n' };
    expect(nativeFindings(() => failed)).toMatchObject([
      { ok: false, text: expect.stringContaining('qordia: no policy') as string },
    ]);
    const nowhere = join(tmpdir(), 'qordia-no-such-runtime.exe');
    expect(nativeFindings(() => answerOf(nowhere, [], { minutes: 1 }))).toMatchObject([
      { ok: false, text: expect.stringContaining('ENOENT') as string },
    ]);
  });
});
