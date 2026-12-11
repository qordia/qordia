import { readFileSync, readdirSync, statSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import { ThemeError, resolveTheme, validateTheme } from './engine.js';

const DEFAULT = new URL('../../../crates/qordia-theme/default/', import.meta.url);

/** The default theme's files, as `qordia theme validate` reads a folder. */
const DEFAULT_FILES: Readonly<Record<string, Uint8Array>> = Object.fromEntries(
  readdirSync(DEFAULT, { recursive: true, encoding: 'utf8' })
    .map((name) => [name.replaceAll('\\', '/'), new URL(name, DEFAULT)] as const)
    .filter(([, url]) => statSync(url).isFile())
    .map(([path, url]) => [path, readFileSync(url)]),
);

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

  it('resolves a theme over the default theme as a desk shows it', async () => {
    const dark = await resolveTheme(DEFAULT_FILES, { mode: 'dark' });
    expect(dark.tokens['color.surface']).toBe('#1b1d21');
    expect(dark.declarations).toContain('--q-color-surface: #1b1d21;\n');
    const still = await resolveTheme(DEFAULT_FILES, { mode: 'light', reducedMotion: true });
    expect(still.tokens['motion.duration.fast']).toBe('0ms');
  });

  it('rejects a theme that does not resolve with every problem', async () => {
    const broken = resolveTheme(withLightColor('focus', '{color.nope}'), { mode: 'light' });
    await expect(broken).rejects.toBeInstanceOf(ThemeError);
    await expect(broken).rejects.toThrow('color.nope');
  });
});
