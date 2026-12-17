import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { afterEach, describe, expect, it, vi } from 'vitest';

import { newFolders } from './desk.fixture';
import { doctor } from './doctor';

const newFolder = newFolders('doctor');
afterEach(() => {
  vi.unstubAllEnvs();
});

describe('qordia doctor', () => {
  it("says the proxy downloads go through, never its password, and the runtime's problem", async () => {
    vi.stubEnv('HTTPS_PROXY', 'http://me:secret@proxy.acme.example:8080');
    vi.stubEnv('HTTP_PROXY', 'me:secret@proxy.acme.example:8080');
    vi.stubEnv('NO_PROXY', '.acme.example');
    // A cache of its own, and a mirror with nothing in it.
    const cache = newFolder();
    vi.stubEnv('QORDIA_CACHE_DIR', cache);
    vi.stubEnv('QORDIA_RUNTIME_MIRROR', pathToFileURL(join(cache, 'nowhere')).href);
    const findings = await doctor('0.0.1', undefined);
    const text = findings.map((finding) => finding.text).join('\n');
    expect(text).toContain('HTTPS_PROXY=http://proxy.acme.example:8080 (with a user and password');
    expect(text).toContain('HTTP_PROXY=proxy.acme.example:8080 (with a user and password');
    expect(text).toContain('NO_PROXY=.acme.example');
    expect(text).not.toContain('secret');
    expect(findings.at(-1)?.ok).toBe(false);
  });
});
