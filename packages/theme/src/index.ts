/**
 * Qordia's theme contract for pages: each token's CSS custom property. In the desk, every
 * contract token reaches the page as one; outside it, `@qordia/theme/theme.css` gives the default
 * theme's. `@qordia/theme/tailwind.css` gives Tailwind v4 utilities over them, such as
 * `bg-q-surface`, and `@qordia/theme/engine` checks a theme package in Node.js.
 *
 * @packageDocumentation
 */
import { CONTRACT } from './generated/contract.js';

export type { ThemeTokens } from '@qordia/protocol';
export { CONTRACT };

/** A token of the contract, by its path, such as `color.textMuted`. */
export type ThemeToken = keyof typeof CONTRACT;

/**
 * The CSS custom property of a contract token, such as `--q-color-text-muted` for
 * `color.textMuted`: write `var(${cssVar('color.textMuted')})`.
 */
export function cssVar(token: ThemeToken): string {
  return CONTRACT[token].variable;
}
