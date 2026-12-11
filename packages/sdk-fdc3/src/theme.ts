/**
 * The desk's theme on an app's own pages: each token as a CSS custom property on `:root`, in the
 * cascade layer `qordia.theme`, kept as the desk's look changes.
 */
import type { Connection, ThemeState } from '@qordia/protocol';

/** Each token's CSS value by its custom property, such as `--q-color-text`. */
export type Variables = ThemeState['variables'];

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
