import { type ThemeToken, cssVar } from '@qordia/theme';

/**
 * What each token is on a page without the desk's theme, as an app with `theme.inject` off has:
 * the system's colours, and the default theme's sizes.
 */
const FALLBACK: Record<Exclude<ThemeToken, `chrome.${string}`>, string> = {
  'color.accent': 'Highlight',
  'color.border': 'GrayText',
  'color.danger': 'CanvasText',
  'color.focus': 'Highlight',
  'color.success': 'CanvasText',
  'color.surface': 'Canvas',
  'color.surfaceHover': 'color-mix(in srgb, currentColor 10%, transparent)',
  'color.surfaceRaised': 'Canvas',
  'color.surfaceSelected': 'Highlight',
  'color.text': 'CanvasText',
  'color.textMuted': 'GrayText',
  'color.textOnAccent': 'HighlightText',
  'color.textOnSelected': 'HighlightText',
  'color.warning': 'CanvasText',
  'elevation.overlay': 'none',
  'elevation.raised': 'none',
  'font.family.body': 'system-ui, sans-serif',
  'font.family.mono': 'ui-monospace, monospace',
  'font.lineHeight': '1.4',
  'font.size.lg': '16px',
  'font.size.md': '14px',
  'font.size.sm': '12px',
  'font.weight.regular': '400',
  'font.weight.strong': '600',
  'motion.duration.fast': '100ms',
  'motion.duration.normal': '200ms',
  'motion.easing.standard': 'ease',
  'radius.lg': '10px',
  'radius.md': '6px',
  'radius.sm': '4px',
  'space.lg': '16px',
  'space.md': '12px',
  'space.sm': '8px',
  'space.xl': '24px',
  'space.xs': '4px',
};

/**
 * The CSS value of the desk's token `name`, with the kit's fallback for a page without the desk's
 * theme: `tokenVar('color.border')` is `var(--q-color-border, GrayText)`.
 */
export function tokenVar(name: keyof typeof FALLBACK): string {
  return `var(${cssVar(name)}, ${FALLBACK[name]})`;
}

const muted = tokenVar('color.textMuted');
const border = tokenVar('color.border');
const focus = tokenVar('color.focus');
const radius = tokenVar('radius.md');
const strong = tokenVar('font.weight.strong');
const small = tokenVar('font.size.sm');
const xs = tokenVar('space.xs');
const sm = tokenVar('space.sm');
const md = tokenVar('space.md');
const lg = tokenVar('space.lg');

/**
 * The kit's look, in the desk's theme, whose tokens reach a page as CSS custom properties. A
 * module page paints its background unless the desk shows a backdrop behind it, as
 * `data-q-backdrop` on its root says.
 */
const CSS = `
:root {
  color-scheme: light dark;
  color: ${tokenVar('color.text')};
  background: ${tokenVar('color.surface')};
}
:root[data-q-backdrop] { background: transparent; }
/* On the body, so that a rem in the theme's tokens stays the user's size. */
body {
  margin: 0;
  font: ${tokenVar('font.size.md')}/${tokenVar('font.lineHeight')}
    ${tokenVar('font.family.body')};
}
/* An outline, as the system's contrast themes show no shadow. A page's own rules win over it. */
:where(:focus-visible) { outline: 2px solid ${focus}; outline-offset: 1px; }
.q-heading {
  margin: 0;
  padding: ${md} ${lg} 0;
  font-size: ${tokenVar('font.size.lg')};
  font-weight: ${strong};
}
.q-muted { margin: 0; padding: 0 ${lg} ${sm}; color: ${muted}; }
.q-flat {
  border: 0;
  border-radius: ${radius};
  background: none;
  color: inherit;
  font: inherit;
  cursor: pointer;
  outline-offset: -2px;
}
.q-flat:hover, .q-flat:focus-visible { background: ${tokenVar('color.surfaceHover')}; }
.q-pick-list { list-style: none; margin: 0; padding: 0 ${sm}; }
.q-pick-list button {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  width: 100%;
  padding: ${sm};
  text-align: start;
}
.q-pick-detail { font-size: ${small}; color: ${muted}; }
.q-actions { display: flex; justify-content: flex-end; padding: ${sm} ${lg} ${md}; }
.q-button {
  padding: ${xs} ${md};
  border: 1px solid ${border};
  border-radius: ${radius};
  background: none;
  color: inherit;
  font: inherit;
  cursor: pointer;
}
.q-toast {
  padding: ${sm} ${md};
  border: 1px solid ${border};
  border-radius: ${tokenVar('radius.lg')};
  background: ${tokenVar('color.surfaceRaised')};
  box-shadow: ${tokenVar('elevation.raised')};
}
.q-toast header { display: flex; align-items: baseline; gap: ${sm}; }
.q-toast-from { flex: 1; font-size: ${small}; color: ${muted}; }
.q-close {
  padding: 0 ${xs};
  border: 0;
  background: none;
  color: inherit;
  font: inherit;
  cursor: pointer;
}
.q-toast h2, .q-toast p {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
}
.q-toast h2 {
  margin: 2px 0;
  font-size: 1em;
  font-weight: ${strong};
  -webkit-line-clamp: 2;
}
.q-toast p { margin: 0; white-space: pre-line; -webkit-line-clamp: 4; }
.q-toast .q-actions { gap: ${sm}; padding: ${sm} 0 0; }
`;

let sheet: CSSStyleSheet | undefined;

/**
 * Gives the page the kit's look, once, then `own`, the page's styles, on top of it. Stylesheets
 * are adopted, so a content security policy that refuses inline styles does not stop them.
 */
export function adoptKit(own?: string): void {
  if (sheet === undefined) {
    sheet = new CSSStyleSheet();
    sheet.replaceSync(CSS);
  }
  const sheets = document.adoptedStyleSheets.includes(sheet) ? [] : [sheet];
  if (own !== undefined) {
    const page = new CSSStyleSheet();
    page.replaceSync(own);
    sheets.push(page);
  }
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, ...sheets];
}
