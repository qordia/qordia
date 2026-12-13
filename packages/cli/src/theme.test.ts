import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { afterAll, describe, expect, it } from 'vitest';

import { checkTheme, newTheme, themeId } from './theme';

const DEFAULT = new URL('../../../crates/qordia-theme/default/', import.meta.url);

const scratch = mkdtempSync(join(tmpdir(), 'qordia-theme-'));
afterAll(() => {
  rmSync(scratch, { recursive: true, force: true });
});

let themes = 0;

/** A new folder holding the default theme, changed by `change`. */
function theme(change: (folder: string) => void = () => undefined): string {
  themes += 1;
  const folder = join(scratch, String(themes));
  cpSync(DEFAULT, folder, { recursive: true });
  change(folder);
  return folder;
}

/** Changes the light colours of the theme in `folder` with `change`. */
function lightColors(folder: string, change: (colors: Record<string, unknown>) => void): void {
  const path = join(folder, 'tokens', 'light.tokens.json');
  const tokens = JSON.parse(readFileSync(path, 'utf8')) as { color: Record<string, unknown> };
  change(tokens.color);
  writeFileSync(path, JSON.stringify(tokens));
}

describe('qordia theme validate', () => {
  it('passes the default theme', async () => {
    await expect(checkTheme(theme())).resolves.toEqual({
      text: 'The theme passes.',
      passed: true,
    });
  });

  it('fails a theme without a token of the contract', async () => {
    const folder = theme((at) => {
      lightColors(at, (colors) => Reflect.deleteProperty(colors, 'focus'));
    });
    const { text, passed } = await checkTheme(folder);
    expect(passed).toBe(false);
    expect(text).toMatch(/^Error: light mode: .*`color\.focus`.*\n {2}Fix: /);
    expect(text).toMatch(/\nThe theme does not pass: 1 error and 0 warnings\.$/);
  });

  it('fails text below WCAG 2.2 AA contrast, which the runtime only logs', async () => {
    const folder = theme((at) => {
      const grey = { colorSpace: 'srgb', components: [0.8, 0.8, 0.8] };
      lightColors(at, (colors) => (colors['textMuted'] = { $value: grey }));
    });
    const { text, passed } = await checkTheme(folder);
    expect(passed).toBe(false);
    expect(text).toMatch(/^Warning: light mode: `color\.textMuted` on .*\n {2}Fix: /);
    expect(text).toMatch(/: 0 errors and 2 warnings\.$/);
  });

  it('fails a theme that holds code, wherever it is', async () => {
    const folder = theme((at) => {
      writeFileSync(join(at, 'tokens', 'x.js'), 'alert(1)');
    });
    const { text } = await checkTheme(folder);
    expect(text).toMatch(
      /^Error: tokens\/x\.js: .*\n.*\nThe theme does not pass: 1 error and 0 warnings\.$/,
    );
  });

  it('checks a package as npm would install it, without the files npm leaves out', async () => {
    const folder = theme((at) => {
      writeFileSync(join(at, 'package.json'), '{"name": "acme-theme", "version": "1.0.0"}');
      mkdirSync(join(at, '.git'));
      writeFileSync(join(at, '.git', 'HEAD'), 'ref: refs/heads/main');
      writeFileSync(join(at, '.gitignore'), 'node_modules');
    });
    await expect(checkTheme(folder)).resolves.toMatchObject({ passed: true });
    const packs = (files: string[]) => () =>
      JSON.stringify([{ files: files.map((path) => ({ path })) }]);
    const { text } = await checkTheme(folder, packs(['package.json', 'tokens/base.tokens.json']));
    expect(text).toMatch(/^Error: qordia-theme\.json: /);
  });

  it('rejects a folder that is not there, or a package npm cannot pack', async () => {
    await expect(checkTheme(join(scratch, 'nothing'))).rejects.toThrow('ENOENT');
    const folder = theme((at) => {
      writeFileSync(join(at, 'package.json'), '{}');
    });
    const fails = () => {
      throw new Error('npm error Invalid package');
    };
    await expect(checkTheme(folder, fails)).rejects.toThrow('Invalid package');
  });
});

describe('qordia theme new', () => {
  it('writes the default theme, named for its folder, which passes as it is', async () => {
    const folder = join(scratch, 'Acme Brand');
    await expect(newTheme(folder)).resolves.toBe('acme-brand');
    const manifest = JSON.parse(readFileSync(join(folder, 'qordia-theme.json'), 'utf8')) as object;
    expect(manifest).toMatchObject({ id: 'acme-brand', name: 'Acme Brand' });
    const tokens = (at: string | URL) => readFileSync(new URL('tokens/light.tokens.json', at));
    expect(tokens(pathToFileURL(`${folder}/`))).toEqual(tokens(DEFAULT));
    await expect(checkTheme(folder)).resolves.toEqual({ text: 'The theme passes.', passed: true });
  });

  it('writes into an empty folder, never over files', async () => {
    const empty = join(scratch, 'empty');
    mkdirSync(empty);
    await expect(newTheme(empty)).resolves.toBe('empty');
    await expect(newTheme(empty)).rejects.toThrow('is not empty');
    await expect(newTheme('')).rejects.toThrow(`${process.cwd()} is not empty`);
  });

  it('gives a long name with other characters an id the engine takes', async () => {
    const name = `.Thème d'été ${'x'.repeat(60)}.`;
    const folder = join(scratch, name);
    await expect(newTheme(folder)).resolves.toBe(`th-me-d-t-${'x'.repeat(46)}`);
    await expect(checkTheme(folder)).resolves.toMatchObject({ passed: true });
  });

  it("makes the folder's name an id a theme may have", () => {
    expect(themeId('Acme Brand')).toBe('acme-brand');
    expect(themeId('.acme.brand-')).toBe('acme.brand');
    expect(themeId('Thème été')).toBe('th-me-t');
    expect(themeId('!!!')).toBe('theme');
    expect(themeId(`${'a'.repeat(55)}-b`)).toBe('a'.repeat(55));
  });
});
