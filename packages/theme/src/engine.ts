/**
 * Qordia's theme engine for Node.js: the Rust crate the runtime runs, compiled to WebAssembly. It
 * checks a theme package as `qordia theme validate` does, and resolves it as a desk would.
 *
 * @packageDocumentation
 */
import { readFile } from 'node:fs/promises';

import type { ThemeTokens } from '@qordia/protocol';

import * as wasm from '../wasm/theme.js';
import { nodeFolder } from './folder';

/** A theme package's files, each by its path from `qordia-theme.json` with `/` between folders. */
export type ThemeFiles = Readonly<Record<string, Uint8Array>>;

/** One problem with a theme. */
export interface ThemeIssue {
  /** The file and the place in it, such as `tokens/light.tokens.json#color.text`. */
  readonly path: string;
  readonly problem: string;
  readonly fix: string;
}

/** What a check finds. */
export interface ThemeReport {
  /** Problems the runtime refuses the theme for. */
  readonly errors: readonly ThemeIssue[];
  /** Problems the runtime logs and `qordia theme validate` refuses: contrast below WCAG 2.2 AA. */
  readonly warnings: readonly ThemeIssue[];
}

/** What checking a theme's `.tgz` finds, with what its `package.json` names, if anything. */
export interface TarballReport extends ThemeReport {
  readonly name?: string;
  readonly version?: string;
}

/** A mode a desk shows. */
export type ThemeMode = 'light' | 'dark' | 'high-contrast';

/** What the system asks for, as a desk sees it. */
export interface ResolveOptions {
  readonly mode: ThemeMode;
  /** Whether the system is dark, which high contrast follows when the theme has no tokens for it. */
  readonly dark?: boolean;
  /** Whether the system asks for less motion, which makes every time 0. */
  readonly reducedMotion?: boolean;
}

/** A theme over the default theme in one mode, as a desk gives it to pages. */
export interface ResolvedTheme {
  /** Each token's CSS value by its path. */
  readonly tokens: ThemeTokens;
  /** Each token's CSS value by its custom property, such as `--q-color-text`. */
  readonly variables: Readonly<Record<string, string>>;
  /** Each token as a CSS custom property, a declaration a line. */
  readonly declarations: string;
}

/** A theme that does not load or resolve, with every problem found. */
export class ThemeError extends Error {
  constructor(readonly issues: readonly ThemeIssue[]) {
    super(issues.map((issue) => `${issue.path}: ${issue.problem}`).join('\n'));
    this.name = 'ThemeError';
  }
}

/** Checks a theme package as the runtime and `qordia theme validate` do. */
export async function validateTheme(files: ThemeFiles): Promise<ThemeReport> {
  return withTheme(files, (theme) => JSON.parse(theme.validate()) as ThemeReport);
}

/**
 * Checks the theme in the folder at `path` as {@link validateTheme} does, reading the folder as
 * the runtime reads a theme's: only the files the check needs. With `files`, the theme is only
 * those files of the folder, such as those npm packs. Rejects when there is no folder.
 */
export async function validateFolder(
  path: string,
  files?: readonly string[],
): Promise<ThemeReport> {
  const folder = nodeFolder(path, files);
  await engine();
  return JSON.parse(wasm.validateFolder(folder)) as ThemeReport;
}

/**
 * Checks the theme in the `.tgz` `bytes`, as npm packs it, as the runtime checks a theme pinned to
 * it by `integrity`, such as `sha512-...`: that it is the one pinned, holds only files and folders
 * inside it, and makes a theme.
 */
export async function validateTarball(
  bytes: Uint8Array,
  integrity: string,
): Promise<TarballReport> {
  await engine();
  return JSON.parse(wasm.validateTarball(bytes, integrity)) as TarballReport;
}

/**
 * Checks a theme's `package.json` holding `bytes` as the runtime does: that it gives no commands,
 * runs no install script and brings no other package.
 */
export async function checkPackageJson(bytes: Uint8Array): Promise<ThemeReport> {
  await engine();
  return JSON.parse(wasm.checkPackageJson(bytes)) as ThemeReport;
}

/**
 * Resolves a theme package over the default theme, as a desk with it shows `options.mode`.
 * Rejects with {@link ThemeError} when the theme does not load or resolve.
 */
export async function resolveTheme(
  files: ThemeFiles,
  options: ResolveOptions,
): Promise<ResolvedTheme> {
  const { mode, dark = false, reducedMotion = false } = options;
  return withTheme(files, (theme) => resolved(() => theme.resolve(mode, dark, reducedMotion)));
}

/**
 * Resolves the theme in the folder at `path` as {@link resolveTheme} does, reading the folder as
 * {@link validateFolder} does, with only `files` of it if given.
 */
export async function resolveFolder(
  path: string,
  options: ResolveOptions,
  files?: readonly string[],
): Promise<ResolvedTheme> {
  const { mode, dark = false, reducedMotion = false } = options;
  const folder = nodeFolder(path, files);
  await engine();
  return resolved(() => wasm.resolveFolder(folder, mode, dark, reducedMotion));
}

/** What `resolve` gives, or the {@link ThemeError} of the problems it throws. */
function resolved(resolve: () => string): ResolvedTheme {
  try {
    return JSON.parse(resolve()) as ResolvedTheme;
  } catch (thrown) {
    if (typeof thrown !== 'string') {
      throw thrown;
    }
    throw new ThemeError(JSON.parse(thrown) as ThemeIssue[]);
  }
}

/** The files of Qordia's default theme, built into the runtime, which a theme may start from. */
export async function defaultThemeFiles(): Promise<ThemeFiles> {
  await engine();
  const texts = JSON.parse(wasm.defaultFiles()) as Record<string, string>;
  const encoder = new TextEncoder();
  return Object.fromEntries(
    Object.entries(texts).map(([path, text]) => [path, encoder.encode(text)]),
  );
}

/** The engine, next to this module. Not a literal in `new URL`, which Vite would rewrite. */
const ENGINE = '../wasm/theme_bg.wasm';
let loaded: Promise<void> | undefined;

/** Loads the engine the first time. */
function engine(): Promise<void> {
  loaded ??= readFile(new URL(ENGINE, import.meta.url)).then((module) => {
    wasm.initSync({ module });
  });
  return loaded;
}

/** Runs `use` on a theme of `files`. */
async function withTheme<T>(files: ThemeFiles, use: (theme: wasm.Theme) => T): Promise<T> {
  await engine();
  const theme = new wasm.Theme();
  try {
    for (const [path, bytes] of Object.entries(files)) {
      theme.add(path, bytes);
    }
    return use(theme);
  } finally {
    theme.free();
  }
}
