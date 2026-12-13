import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import {
  ThemeError,
  checkPackageJson,
  defaultThemeFiles,
  resolveFolder,
  resolveTheme,
  validateFolder,
  validateTarball,
  validateTheme,
} from './engine.js';

const DEFAULT = new URL('../../../crates/qordia-theme/default/', import.meta.url);

/** The default theme's files. */
const DEFAULT_FILES = await defaultThemeFiles();

/** The default theme with the value of its light `color.<token>` replaced. */
function withLightColor(token: string, $value: unknown): Record<string, Uint8Array> {
  const path = 'tokens/light.tokens.json';
  const tokens = JSON.parse(new TextDecoder().decode(DEFAULT_FILES[path])) as {
    color: Record<string, unknown>;
  };
  tokens.color[token] = { $value };
  return { ...DEFAULT_FILES, [path]: new TextEncoder().encode(JSON.stringify(tokens)) };
}

describe('@qordia/theme/engine', () => {
  it('finds nothing in the default theme', async () => {
    await expect(validateTheme(DEFAULT_FILES)).resolves.toEqual({ errors: [], warnings: [] });
  });

  it('refuses code, and warns of text below WCAG 2.2 AA contrast', async () => {
    const script = new TextEncoder().encode('alert(1)');
    const code = await validateTheme({ ...DEFAULT_FILES, 'tokens/x.js': script });
    expect(code.errors.map((issue) => issue.path)).toEqual(['tokens/x.js']);
    const grey = { colorSpace: 'srgb', components: [0.8, 0.8, 0.8] };
    const faint = await validateTheme(withLightColor('textMuted', grey));
    expect(faint.errors).toEqual([]);
    expect(faint.warnings.map((issue) => issue.problem).join()).toContain('color.textMuted');
  });

  it('refuses a .tgz other than the integrity pins', async () => {
    const bytes = new TextEncoder().encode('not a tgz');
    const { errors } = await validateTarball(bytes, 'sha512-AAAA');
    expect(errors.map(({ path }) => path)).toEqual(['.']);
    expect(errors[0]?.problem).toMatch(/^it is not the \.tgz the integrity sha512-AAAA pins/);
  });

  it('checks a package.json alone, as npm says a package has it', async () => {
    const listed = { name: 't', dependencies: { x: '1' }, dist: {} };
    const { errors } = await checkPackageJson(new TextEncoder().encode(JSON.stringify(listed)));
    expect(errors.map((issue) => issue.path)).toEqual(['package.json#dependencies']);
  });

  it('resolves a theme over the default theme as a desk shows it', async () => {
    const dark = await resolveTheme(DEFAULT_FILES, { mode: 'dark' });
    expect(dark.tokens['color.surface']).toBe('#1b1d21');
    expect(dark.declarations).toContain('--q-color-surface: #1b1d21;\n');
    expect(dark.variables['--q-color-surface']).toBe('#1b1d21');
    const still = await resolveTheme(DEFAULT_FILES, { mode: 'light', reducedMotion: true });
    expect(still.tokens['motion.duration.fast']).toBe('0ms');
  });

  it('rejects a theme that does not resolve with every problem', async () => {
    const broken = resolveTheme(withLightColor('focus', '{color.nope}'), { mode: 'light' });
    await expect(broken).rejects.toBeInstanceOf(ThemeError);
    await expect(broken).rejects.toThrow('color.nope');
  });
});

const scratch = mkdtempSync(join(tmpdir(), 'qordia-folder-'));
afterAll(() => {
  rmSync(scratch, { recursive: true, force: true });
});
let folders = 0;

/** A new folder holding the default theme, changed by `change`. */
function folder(change: (at: string) => void = () => undefined): string {
  folders += 1;
  const at = join(scratch, String(folders));
  cpSync(DEFAULT, at, { recursive: true });
  change(at);
  return at;
}

describe('a theme folder, as the engine reads it', () => {
  const paths = (issues: readonly { path: string }[]) => issues.map((issue) => issue.path);

  it('is checked as the runtime checks a folder', async () => {
    await expect(validateFolder(folder())).resolves.toEqual({ errors: [], warnings: [] });
  });

  it('lists a link as a file, read only once the theme names it, as the runtime does', async () => {
    const outside = mkdtempSync(join(scratch, 'outside-'));
    writeFileSync(join(outside, 'x.js'), 'alert(1)');
    const at = folder((theme) => {
      symlinkSync(outside, join(theme, 'old.png'), 'junction');
    });
    await expect(validateFolder(at)).resolves.toEqual({ errors: [], warnings: [] });
  });

  it('is refused past as many files and folders as the runtime lists', async () => {
    // `Limit::ModuleFiles`, which the default theme's six files and folders take from.
    const at = folder((theme) => {
      mkdirSync(join(theme, 'many'));
      for (let n = 0; n < 1000; n += 1) {
        writeFileSync(join(theme, 'many', `${String(n)}.txt`), '');
      }
    });
    const { errors } = await validateFolder(at);
    expect(paths(errors)).toEqual(['.']);
    expect(errors[0]?.problem).toContain('too large');
  });

  it('gives no more of a file than the check reads, so a larger one is too large', async () => {
    const at = folder((theme) => {
      const tokens = join(theme, 'tokens', 'light.tokens.json');
      writeFileSync(tokens, readFileSync(tokens, 'utf8') + ' '.repeat(5 * 1024 * 1024));
    });
    const { errors } = await validateFolder(at);
    expect(errors.map((issue) => issue.fix).join()).toContain('under 4194304 bytes');
  });

  it('rejects a folder that is not there', async () => {
    await expect(validateFolder(join(scratch, 'nothing'))).rejects.toThrow('ENOENT');
  });
});

describe('a theme folder, resolved', () => {
  it('resolves as the folder holds it, or rejects with every problem', async () => {
    const at = folder((theme) => {
      const path = join(theme, 'tokens', 'dark.tokens.json');
      const tokens = JSON.parse(readFileSync(path, 'utf8')) as { color: Record<string, unknown> };
      tokens.color['surface'] = { $value: { colorSpace: 'srgb', components: [0.29, 0.08, 0.55] } };
      writeFileSync(path, JSON.stringify(tokens));
    });
    const dark = await resolveFolder(at, { mode: 'dark', dark: true });
    expect(dark.variables['--q-color-surface']).toBe('#4a148c');
    const broken = folder((theme) => {
      writeFileSync(join(theme, 'qordia-theme.json'), '{');
    });
    await expect(resolveFolder(broken, { mode: 'light' })).rejects.toBeInstanceOf(ThemeError);
  });
});
