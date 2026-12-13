import { vi } from 'vitest';

/** A constructed stylesheet as a browser with cascade layers makes it: happy-dom has none. */
export interface LayeredSheet extends CSSStyleSheet {
  /** The text it was given. */
  readonly text: string;
  /** The style of the one rule in its one layer. */
  readonly root: { style: CSSStyleDeclaration };
}

/**
 * Makes `new CSSStyleSheet()` give sheets whose first rule holds one rule, as
 * `@layer x { :root {} }` does in a browser, or none with `layers` false. Returns the sheets made.
 */
export function stubLayeredSheets(layers = true): LayeredSheet[] {
  const made: LayeredSheet[] = [];
  const Real = globalThis.CSSStyleSheet;
  class Layered extends Real {
    text = '';
    readonly root = { style: document.createElement('div').style };
    constructor() {
      super();
      // happy-dom keeps the rules in a field of each sheet.
      const rules = layers ? [{ cssRules: [this.root] }] : [];
      Object.defineProperty(this, 'cssRules', { value: rules });
      made.push(this);
    }
    override replaceSync(text: string): void {
      this.text = text;
    }
  }
  vi.stubGlobal('CSSStyleSheet', Layered);
  return made;
}
