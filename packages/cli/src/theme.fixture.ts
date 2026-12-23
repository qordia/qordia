/** Qordia's default theme, for tests that change a copy of it. */
import { cpSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';

export const DEFAULT_THEME = new URL('../../../crates/qordia-theme/default/', import.meta.url);

/** Copies the default theme into `folder`. */
export function copyTheme(folder: string): void {
  cpSync(DEFAULT_THEME, folder, { recursive: true });
}

/** Changes the light colours of the theme in `folder` with `change`. */
export function lightColors(
  folder: string,
  change: (colors: Record<string, unknown>) => void,
): void {
  const path = join(folder, 'tokens', 'light.tokens.json');
  const tokens = JSON.parse(readFileSync(path, 'utf8')) as { color: Record<string, unknown> };
  change(tokens.color);
  writeFileSync(path, JSON.stringify(tokens));
}

/** An npm that says it packs `files` of a package, as `npm pack --dry-run --json` did before npm 12. */
export function packs(files: string[]): () => string {
  return () => JSON.stringify([{ files: files.map((path) => ({ path })) }]);
}

/** A light muted text colour too pale to read on the default theme's background. */
export const PALE_TEXT = { $value: { colorSpace: 'srgb', components: [0.8, 0.8, 0.8] } };

/** Makes the light muted text of the theme in `folder` too pale to read on its background. */
export function paleText(folder: string): void {
  lightColors(folder, (colors) => (colors['textMuted'] = PALE_TEXT));
}

/** A `.tgz` of `files`, by path, as npm packs a package: each in the folder `package`. */
export function tarball(files: Record<string, string | Uint8Array>): Buffer {
  const blocks: Buffer[] = [];
  for (const [path, contents] of Object.entries(files)) {
    const data = Buffer.from(contents);
    const header = Buffer.alloc(512);
    header.write(`package/${path}`, 0, 100);
    header.write('0000644', 100);
    header.write('0000000', 108);
    header.write('0000000', 116);
    header.write(data.length.toString(8).padStart(11, '0'), 124);
    header.write('00000000000', 136);
    header.write(' '.repeat(8), 148);
    header.write('0', 156);
    header.write('ustar', 257);
    header.write('00', 263);
    const sum = header.reduce((total, byte) => total + byte, 0);
    header.write(sum.toString(8).padStart(6, '0'), 148);
    blocks.push(header, data, Buffer.alloc((512 - (data.length % 512)) % 512));
  }
  return gzipSync(Buffer.concat([...blocks, Buffer.alloc(1024)]));
}
