import { createHash } from 'node:crypto';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { defaultThemeFiles } from '@qordia/theme/engine';
import { afterAll, describe, expect, it } from 'vitest';

import { addTheme } from './add';
import type { Npm } from './npm';
import { PALE_TEXT, copyTheme, tarball } from './theme.fixture';

const NAME = '@acme/qordia-theme';
const BOM = String.fromCharCode(0xfeff);
const DEFAULT = await defaultThemeFiles();

/** The flags of each install, which beat the desk's npm settings. */
const FLAGS = ['--save', '--save-prod', '--save-exact', '--ignore-scripts'];
const PLAIN = ['--loglevel=notice', '--color=false'];

/** A package's files, by path. */
type Files = Record<string, string | Uint8Array>;

const scratch = realpathSync(mkdtempSync(join(tmpdir(), 'qordia-add-')));
afterAll(() => {
  rmSync(scratch, { recursive: true, force: true });
});

let desks = 0;

/** A new desk's manifest, `qordia.json` in a folder of its own, holding `text`. */
function desk(text: object | string = {}): string {
  desks += 1;
  const folder = join(scratch, String(desks), 'desk');
  mkdirSync(folder, { recursive: true });
  const path = join(folder, 'qordia.json');
  writeFileSync(path, typeof text === 'string' ? text : JSON.stringify(text));
  return path;
}

/** Installs the default theme in `folder`, as the package `NAME` at `version`. */
function installed(folder: string, version: string): void {
  copyTheme(folder);
  writeFileSync(join(folder, 'package.json'), JSON.stringify({ name: NAME, version }));
}

interface Fake {
  /** Changes the files of the theme npm packs. */
  change?: (files: Files) => void;
  /** More of what the registry lists. */
  listed?: object;
  /** Whether `npm view` prints a list even of one version, as npm 12 does. */
  lists?: boolean;
  /** Where npm keeps the desk's packages, if not the desk's folder. */
  prefix?: string;
  /** What `npm install --dry-run` prints. */
  plan?: string;
  /** Whether `npm install` puts the theme in `node_modules` of the folder npm keeps packages in. */
  installs?: boolean;
}

interface Call {
  args: readonly string[];
  cwd: string;
  env?: Record<string, string> | undefined;
}

/**
 * npm, as far as the command uses it: `prefix`, `view` of what the registry lists, `pack` of the
 * default theme as a `.tgz` where the environment says, and `install`, planned or done. Each call
 * is kept in `calls`.
 */
function fakeNpm(fake: Fake = {}) {
  const { installs = true } = fake;
  const version = '1.2.0';
  const files: Files = { ...DEFAULT };
  files['package.json'] = JSON.stringify({ name: NAME, version });
  fake.change?.(files);
  const packed = tarball(files);
  const integrity = `sha512-${createHash('sha512').update(packed).digest('base64')}`;
  const calls: Call[] = [];
  const run: Npm = (args, cwd, env) => {
    calls.push({ args, cwd, env });
    const at = fake.prefix ?? cwd;
    if (args[0] === 'prefix') {
      return `${at}\n`;
    } else if (args[0] === 'view') {
      const one = { name: NAME, version, dist: { integrity }, ...fake.listed };
      return JSON.stringify(fake.lists ? [one] : one);
    } else if (args[0] === 'pack') {
      writeFileSync(join(String(env?.['npm_config_pack_destination']), 'theme.tgz'), packed);
    } else if (args.includes('--dry-run')) {
      return fake.plan ?? `add ${NAME} ${version}\n\nadded 1 package in 1s\n`;
    } else if (installs) {
      installed(join(at, 'node_modules', NAME), version);
    }
    return '';
  };
  return { run, calls };
}

const read = (path: string) => JSON.parse(readFileSync(path, 'utf8')) as unknown;
const verbs = (calls: Call[]) =>
  calls.map(({ args }) => (args.includes('--dry-run') ? `${String(args[0])} --dry-run` : args[0]));

describe('qordia add theme', () => {
  it('checks the version the registry lists, then installs it and names it', async () => {
    const manifest = desk({ apps: [], theme: { source: './old', integrity: 'x', mode: 'dark' } });
    const npm = fakeNpm();
    const { text, added } = await addTheme(`${NAME}@latest`, manifest, npm.run);
    const folder = dirname(manifest);
    expect(added).toBe(true);
    expect(text).toBe(
      `Added ${NAME} 1.2.0 as the desk's theme in ${manifest}, installed in ${folder}.\n` +
        'The theme is no longer pinned by its integrity: a computer whose machine policy sets ' +
        "RequireModuleIntegrity shows the desk with Qordia's default theme.",
    );
    const [, , packed] = npm.calls;
    expect(npm.calls).toEqual([
      { args: ['prefix'], cwd: folder },
      { args: ['view', `${NAME}@latest`, '--json'], cwd: folder },
      { args: ['pack', `${NAME}@1.2.0`, '--ignore-scripts'], cwd: folder, env: packed?.env },
      { args: ['install', ...FLAGS, ...PLAIN, '--dry-run', `${NAME}@1.2.0`], cwd: folder },
      { args: ['install', ...FLAGS, ...PLAIN, `${NAME}@1.2.0`], cwd: folder },
    ]);
    expect(existsSync(packed?.env?.['npm_config_pack_destination'] ?? '')).toBe(false);
    expect(read(manifest)).toEqual({ apps: [], theme: { source: NAME, mode: 'dark' } });
  });

  it('names a theme npm finds up to date', async () => {
    const manifest = desk();
    const { added } = await addTheme(NAME, manifest, fakeNpm({ plan: '\nup to date in 1s\n' }).run);
    expect(added).toBe(true);
    expect(read(manifest)).toEqual({ theme: { source: NAME } });
  });

  it('installs the theme where npm keeps the packages above the desk, and says so', async () => {
    const manifest = desk();
    const above = dirname(dirname(manifest));
    const { text } = await addTheme(NAME, manifest, fakeNpm({ prefix: above }).run);
    expect(text).toBe(
      `Added ${NAME} 1.2.0 as the desk's theme in ${manifest}, installed in ${above}.`,
    );
  });

  it('adds a theme whose contrast is low, which the runtime only logs, saying so', async () => {
    const pale = (files: Files) => {
      const light = new TextDecoder().decode(DEFAULT['tokens/light.tokens.json']);
      const tokens = JSON.parse(light) as { color: Record<string, unknown> };
      tokens.color['textMuted'] = PALE_TEXT;
      files['tokens/light.tokens.json'] = JSON.stringify(tokens);
    };
    const { text, added } = await addTheme(NAME, desk(), fakeNpm({ change: pale }).run);
    expect(added).toBe(true);
    expect(text).toMatch(/^Warning: light mode: `color\.textMuted` .*\n(.*\n)*Added /);
  });

  it('reads a manifest with a BOM, and says a signed one must be signed again', async () => {
    const manifest = desk(`${BOM}{ "theme": { "mode": "light" } }`);
    writeFileSync(`${manifest}.jws`, 'x');
    const { text } = await addTheme(NAME, manifest, fakeNpm().run);
    expect(text).toMatch(/\nSign the manifest again with `qordia manifest sign`: its signature/);
    expect(read(manifest)).toEqual({ theme: { mode: 'light', source: NAME } });
  });
});

describe('qordia add theme, refusing a theme', () => {
  it('leaves the desk as it was, having only asked npm what it is', async () => {
    const manifest = desk(`{ "theme": { "source": "${NAME}" } }`);
    const before = join(dirname(manifest), 'node_modules', NAME);
    installed(before, '1.0.0');
    const npm = fakeNpm({ change: (files) => (files['x.js'] = 'alert(1)') });
    const { text, added } = await addTheme(NAME, manifest, npm.run);
    expect(added).toBe(false);
    expect(text).toMatch(/^Error: x\.js: .*\n.*\nThe desk would not load \S+ 1\.2\.0, so nothing /);
    expect(verbs(npm.calls)).toEqual(['prefix', 'view', 'pack']);
    expect(read(join(before, 'package.json'))).toEqual({ name: NAME, version: '1.0.0' });
    expect(readFileSync(manifest, 'utf8')).toBe(`{ "theme": { "source": "${NAME}" } }`);
  });

  it('refuses what the registry lists that its own package.json does not', async () => {
    for (const lists of [false, true]) {
      const npm = fakeNpm({ lists, listed: { dependencies: { x: '1.0.0' } } });
      const { text, added } = await addTheme(NAME, desk(), npm.run);
      expect(added).toBe(false);
      expect(text).toMatch(
        /^Error: the registry's package\.json#dependencies: .* no other package\n/,
      );
      expect(verbs(npm.calls)).toEqual(['prefix', 'view', 'pack']);
    }
  });

  it('refuses a package whose own package.json names another version, or none', async () => {
    const change = (files: Files) => {
      files['package.json'] = JSON.stringify({ name: NAME, version: '9.0.0' });
    };
    const missing = (files: Files) => {
      Reflect.deleteProperty(files, 'package.json');
    };
    for (const npm of [fakeNpm({ change }), fakeNpm({ change: missing })]) {
      const { text, added } = await addTheme(NAME, desk(), npm.run);
      expect(added).toBe(false);
      expect(text).toMatch(/^Error: package\.json: it does not name \S+ 1\.2\.0, as the registry /);
    }
  });

  it('refuses a package other than the registry lists, and fails on no one version', async () => {
    const manifest = desk();
    const other = fakeNpm({ listed: { dist: { integrity: 'sha512-other' } } });
    const { text, added } = await addTheme(NAME, manifest, other.run);
    expect(added).toBe(false);
    expect(text).toMatch(/^Error: \.: it is not the \.tgz the integrity sha512-other pins\n/);
    for (const listed of [{ version: '1.x' }, { name: 'other' }, { dist: {} }]) {
      await expect(addTheme(NAME, manifest, fakeNpm({ listed }).run)).rejects.toThrow(
        `npm's registry lists no one version of ${NAME}`,
      );
    }
    const many: Npm = (args) => (args[0] === 'view' ? '[{}, {}]' : `${dirname(manifest)}\n`);
    await expect(addTheme(`${NAME}@1`, manifest, many)).rejects.toThrow('no one version');
    const none: Npm = (args) => (args[0] === 'view' ? '' : `${dirname(manifest)}\n`);
    await expect(addTheme(NAME, manifest, none)).rejects.toThrow('no one version');
    expect(read(manifest)).toEqual({});
  });
});

describe('qordia add theme, refusing a desk', () => {
  it('takes only a package name, with a version or a tag, and runs npm for no other', async () => {
    const manifest = desk();
    const npm = fakeNpm();
    for (const spec of [
      ...['--no-ignore-scripts', '-g', 'Acme', '.x', '_x', '@s/.x', '..', './theme', 'file:../t'],
      ...['https://x.example/t.tgz', 'a@^1.0', 'a@~1', 'a@-1', 'a@', 'a b', 'a&b', 'a'.repeat(215)],
    ]) {
      await expect(addTheme(spec, manifest, npm.run)).rejects.toThrow('is not an npm package');
    }
    expect(npm.calls).toEqual([]);
  });

  it('runs npm for nothing when the desk is not one npm can change', async () => {
    const npm = fakeNpm();
    await expect(addTheme('t', join(scratch, 'none.json'), npm.run)).rejects.toThrow('ENOENT');
    const pnpm = desk();
    writeFileSync(join(dirname(pnpm), '..', 'pnpm-lock.yaml'), '');
    await expect(addTheme('t', pnpm, npm.run)).rejects.toThrow(
      /pnpm-lock\.yaml shows another package manager keeps the desk's packages/,
    );
    for (const text of ['null', '[]', '"x"', '{ "theme": "x" }', '{ "theme": [] }']) {
      await expect(addTheme('t', desk(text), npm.run)).rejects.toThrow("is not a desk's manifest");
    }
    const locked = desk();
    chmodSync(locked, 0o444);
    await expect(addTheme('t', locked, npm.run)).rejects.toThrow(/EACCES|EPERM/);
    chmodSync(locked, 0o644);
    expect(npm.calls).toEqual([]);
  });

  it('fails when npm would keep the theme where the desk does not look', async () => {
    const manifest = desk();
    const npm = fakeNpm({ prefix: join(scratch, 'elsewhere') });
    await expect(addTheme(NAME, manifest, npm.run)).rejects.toThrow(
      `npm would install the theme in ${join(scratch, 'elsewhere')}, where the desk does not look`,
    );
    expect(verbs(npm.calls)).toEqual(['prefix']);
  });

  it('installs nothing when npm would change other packages of the desk', async () => {
    const manifest = desk();
    const plan = [`add ${NAME} 1.2.0`, 'remove @acme/dock 1.0.0', 'add lodash 4.17.21', ''].join(
      '\n',
    );
    const npm = fakeNpm({ plan });
    await expect(addTheme(NAME, manifest, npm.run)).rejects.toThrow(
      `npm would also change other packages in ${dirname(manifest)}, so nothing is installed:\n` +
        '  remove @acme/dock 1.0.0\n  add lodash 4.17.21\n',
    );
    expect(verbs(npm.calls)).toEqual(['prefix', 'view', 'pack', 'install --dry-run']);
    // As with `loglevel=silent` where the flags do not reach npm.
    const silent = fakeNpm({ plan: '' });
    await expect(addTheme(NAME, manifest, silent.run)).rejects.toThrow(
      `npm did not say what it would install in ${dirname(manifest)}, so nothing is installed`,
    );
    expect(verbs(silent.calls)).toEqual(['prefix', 'view', 'pack', 'install --dry-run']);
    expect(read(manifest)).toEqual({});
  });
});

describe('qordia add theme, when npm installs other than it was asked', () => {
  it('fails, writing no manifest, unless the desk would load the theme checked', async () => {
    const named = { theme: { source: NAME } };
    const stale = [desk(), desk(named)] as const;
    for (const [manifest, file, text] of [
      [stale[0], 'x.js', 'alert(1)'],
      [stale[1], 'package.json', '{'],
    ] as const) {
      const folder = dirname(manifest);
      const at = join(folder, 'node_modules', NAME);
      const npm = fakeNpm();
      const run: Npm = (args, cwd, env) => {
        const done = npm.run(args, cwd, env);
        if (args[0] === 'install' && !args.includes('--dry-run')) {
          writeFileSync(join(at, file), text);
        }
        return done;
      };
      const failed = addTheme(NAME, manifest, run);
      await expect(failed).rejects.toThrow(
        `npm installed ${NAME} 1.2.0 in ${folder}, but the desk would not load it from ${at}, so ` +
          `the manifest is not changed. Remove it with npm uninstall ${NAME} there, or install `,
      );
    }
    const which =
      /the version it had\. Until then the desk, which names \S+, shows Qordia's default/;
    const nowhere = desk(named);
    await expect(addTheme(NAME, nowhere, fakeNpm({ installs: false }).run)).rejects.toThrow(which);
    await expect(addTheme(NAME, nowhere, fakeNpm({ installs: false }).run)).rejects.toThrow(
      `but the desk would not load it from node_modules above ${dirname(nowhere)}`,
    );
    expect([...stale, nowhere].map(read)).toEqual([{}, named, named]);
  });
});

describe('qordia add theme, in a manifest written by hand', () => {
  it('keeps the rest of it as it is written', async () => {
    const manifest = desk('{\n  "apps": [ ],\n  "theme": { "mode": "dark" }\n}\n');
    await addTheme(NAME, manifest, fakeNpm().run);
    expect(readFileSync(manifest, 'utf8')).toMatch(/^\{\n {2}"apps": \[ \],\n {2}"theme": \{/);
    expect(read(manifest)).toEqual({ apps: [], theme: { mode: 'dark', source: NAME } });
  });
});
