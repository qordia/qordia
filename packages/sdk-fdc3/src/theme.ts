/**
 * The desk's theme on an app's own pages: each token as a CSS custom property on `:root`, in the
 * cascade layer `qordia.theme`, kept as the desk's look changes, and the theme's fonts.
 */
import type { Connection, FontStyle, ThemeState } from '@qordia/protocol';

/** Each token's CSS value by its custom property, such as `--q-color-text`. */
export type Variables = ThemeState['variables'];

/** One of the theme's fonts: its family, the address of its file, and what it holds. */
export interface Font {
  family: string;
  src: string;
  weight: string;
  style: FontStyle;
}

/** The desk's theme for a page, as the runtime gives it when the window opens. */
export interface PageTheme {
  variables: Variables;
  fonts: Font[];
}

/**
 * Gives `document` the theme's `variables`, then keeps them current over `connection`: from each
 * `theme.changed`, and once from `get_theme`, as the look may have changed since the window
 * opened. The page's own rules for a `--q-*` property win if they are in no layer, or in a layer
 * the page orders after this one, as `@layer qordia.theme, app;` does: an adopted sheet comes
 * after the page's, so a layer named first there would be the stronger. Each value is set as a
 * property's, so none can add a rule to the page.
 */
export function installTheme(
  document: Document,
  connection: Connection,
  variables: Variables,
): void {
  const style = adoptRoot(document);
  if (style === undefined) {
    return;
  }
  const apply = (next: Variables): void => {
    style.cssText = '';
    for (const [name, value] of Object.entries(next)) {
      style.setProperty(name, value);
    }
  };
  apply(variables);
  // An event is newer than an answer that comes after it.
  let heard = false;
  connection
    .watch((event) => {
      if (event.type === 'theme.changed') {
        heard = true;
        apply(event.theme.variables);
      }
    })
    .then(() => connection.invoke<ThemeState>('get_theme', {}))
    .then((state) => {
      if (!heard) {
        apply(state.variables);
      }
    })
    .catch((error: unknown) => {
      console.warn('Qordia: the page keeps the theme it opened with', error);
    });
}

/**
 * The style of `:root` in a stylesheet the page adopts, in the cascade layer `qordia.theme`, or
 * `undefined` in a browser without stylesheets a script makes, or without cascade layers.
 */
function adoptRoot(document: Document): CSSStyleDeclaration | undefined {
  if (!('adoptedStyleSheets' in document)) {
    return undefined;
  }
  const sheet = new CSSStyleSheet();
  sheet.replaceSync('@layer qordia.theme { :root {} }');
  const layer = sheet.cssRules[0] as CSSGroupingRule | undefined;
  const root = layer?.cssRules[0] as CSSStyleRule | undefined;
  if (root === undefined) {
    return undefined;
  }
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  return root.style;
}

/**
 * Adds the theme's `fonts` to `document`'s, each loaded once the page uses it. Their families are
 * the theme's renamed after it, as the variables name them, so they never join a page's own faces.
 * A face takes the address as a string, so no font can add a rule to the page. A browser without
 * script-made faces gets none.
 */
export function installFonts(document: Document, fonts: readonly Font[]): void {
  if (typeof FontFace === 'undefined' || !('fonts' in document)) {
    return;
  }
  for (const font of fonts) {
    const source = `url(${JSON.stringify(font.src)})`;
    document.fonts.add(
      new FontFace(font.family, source, { weight: font.weight, style: font.style }),
    );
  }
}
