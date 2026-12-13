import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { request } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { type Preview, previewTheme } from './preview';
import { MODES, SCENES } from './preview/scenes';
import { copyTheme, lightColors, packs } from './theme.fixture';

const scratch = mkdtempSync(join(tmpdir(), 'qordia-preview-'));
afterAll(() => {
  rmSync(scratch, { recursive: true, force: true });
});

/** The default theme in a new folder `name`, its light surface `#ede3f7`. */
function lilac(name: string): string {
  const folder = join(scratch, name);
  copyTheme(folder);
  lightColors(folder, (colors) => {
    colors['surface'] = { $value: { colorSpace: 'srgb', components: [0.93, 0.89, 0.97] } };
  });
  return folder;
}

interface Answer {
  status: number;
  headers: Record<string, string | string[] | undefined>;
  body: string;
}

/** What the server at `url` answers to `method` `path`, asked for the host `host`, by default its. */
function ask(url: string, path: string, method = 'GET', host = new URL(url).host): Promise<Answer> {
  return new Promise((done, failed) => {
    const asked = request(new URL(path, url), { method, headers: { host } }, (response) => {
      let body = '';
      response.setEncoding('utf8');
      response.on('data', (chunk: string) => (body += chunk));
      response.on('end', () => {
        done({ status: response.statusCode ?? 0, headers: response.headers, body });
      });
    });
    asked.on('error', failed);
    asked.end();
  });
}

describe('qordia theme preview', () => {
  let preview: Preview;
  let url: string;
  const folder = lilac('lilac');

  beforeAll(async () => {
    preview = await previewTheme(folder);
    url = preview.url ?? '';
  });
  afterAll(() => preview.close());

  it('serves on this computer, at a free port, a theme with only warnings', () => {
    expect(url).toMatch(/^http:\/\/127\.0\.0\.1:\d+\/$/);
    const lines = preview.text.split('\n');
    expect(lines[0]).toMatch(/^Warning: light mode: `color.border` on `color.surface` /);
    expect(lines.at(-1)).toBe(`Previewing the theme in ${folder} at ${url}. Press Ctrl+C to stop.`);
  });

  it('shows each scene in each mode, in a page that runs only its own scripts', async () => {
    const { status, headers, body } = await ask(url, '/');
    expect(status).toBe(200);
    expect(headers['content-type']).toBe('text/html; charset=utf-8');
    expect(headers['content-security-policy']).toContain("script-src 'self' 'wasm-unsafe-eval'");
    expect(body.match(/<iframe /g)).toHaveLength(SCENES.length * MODES.length);
    expect(body).toContain('<iframe src="/frame.html?scene=dock&amp;mode=dark"');
    expect(body).toContain('<title>lilac: Qordia theme preview</title>');
    const frame = await ask(url, '/frame.html');
    expect(frame.body).toContain('<script type="module" src="/preview.js"></script>');
  });

  it("gives the frames the theme's values in each mode", async () => {
    const { headers, body } = await ask(url, '/theme.json');
    expect(headers['content-type']).toBe('application/json');
    const variables = JSON.parse(body) as Record<string, Record<string, string>>;
    expect(Object.keys(variables)).toEqual(['light', 'dark', 'high-contrast']);
    expect(variables['light']?.['--q-color-surface']).toBe('#ede3f7');
    expect(variables['dark']?.['--q-color-surface']).toBe('#1b1d21');
  });

  it('serves nothing else, nothing but reads, and nothing to another host name', async () => {
    expect((await ask(url, '/qordia-theme.json')).status).toBe(404);
    expect((await ask(url, '/', 'GET', 'attacker.example')).status).toBe(404);
    const posted = await ask(url, '/', 'POST');
    expect([posted.status, posted.headers['allow']]).toEqual([405, 'GET, HEAD']);
    const head = await ask(url, '/', 'HEAD');
    expect([head.status, head.body]).toEqual([200, '']);
  });

  it('cannot serve at a port in use, and stops when closed', async () => {
    const port = Number(new URL(url).port);
    await expect(previewTheme(folder, { port })).rejects.toThrow('EADDRINUSE');
    const other = await previewTheme(folder);
    await other.close();
    await expect(ask(other.url ?? '', '/')).rejects.toThrow('ECONNREFUSED');
  });
});

describe('qordia theme preview of a theme the desk would not load', () => {
  it('says why, and serves nothing', async () => {
    const folder = lilac('packed');
    writeFileSync(join(folder, 'package.json'), '{"name": "acme-theme", "version": "1.0.0"}');
    const preview = await previewTheme(folder, { run: packs(['package.json']) });
    expect(preview.url).toBeUndefined();
    expect(preview.text).toMatch(/^Error: qordia-theme\.json: /);
    expect(preview.text).toMatch(
      /\nThe desk would not load the theme, so there is nothing to preview\.$/,
    );
    await preview.close();
  });
});
