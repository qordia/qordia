import type { Message, Plural, StringsInfo } from '@qordia/protocol';

/** Strings by locale, then by name, such as `{ en: { pin: 'Pin' } }`. */
export type Catalogs = Readonly<StringsInfo['strings']>;

/** Strings by locale, then by name, English among them: their names are those of the English. */
export type OwnCatalogs<Name extends string> = Catalogs & {
  readonly en: Readonly<Record<Name, Message>>;
};

/** What fills a string's placeholders, by name: `{ count: 3 }` fills `{count}`. */
export type Values = Readonly<Record<string, string | number>>;

/** Strings in the user's locale, as a page shows them, of the names `Name`. */
export interface Strings<Name extends string = string> {
  /** The locale the page shows: the first of the chain with any strings, such as `fr`. */
  readonly locale: string;
  /**
   * The user's own locale, the first of the chain, such as `en-GB`, which dates and numbers
   * follow, though no strings may be in it.
   */
  readonly userLocale: string;
  /** The direction the locale's script runs in. */
  readonly dir: 'ltr' | 'rtl';
  /**
   * The string named `name`, from the first locale of the chain that has it, with each
   * `{placeholder}` filled from `values`, a number as the user's locale writes it. A plural takes
   * the form the string's locale has for `values.count`, else `other`. A name with no string comes
   * back as it is, with a warning the first time.
   */
  text(name: Name, values?: Values): string;
}

/** The scripts written right to left, by their ISO 15924 codes. */
const RIGHT_TO_LEFT = new Set(['Adlm', 'Arab', 'Hebr', 'Nkoo', 'Rohg', 'Syrc', 'Thaa']);

/** The direction that the script of `locale` runs in. */
export function direction(locale: string): 'ltr' | 'rtl' {
  return RIGHT_TO_LEFT.has(new Intl.Locale(locale).maximize().script ?? '') ? 'rtl' : 'ltr';
}

/** A placeholder: a name of letters and digits, starting with a letter, in braces. */
const PLACEHOLDER = /\{([A-Za-z][A-Za-z0-9]*)\}/g;

/**
 * The strings for the locales of `chain`, first to last, such as `['fr-CA', 'fr', 'en']` as the
 * desk gives a module: at each locale, those `given`, then the `own`. Locales match in any case,
 * as in BCP 47: `fr-ca` is `fr-CA`.
 */
export function createStrings(chain: readonly string[], given: Catalogs, own: Catalogs): Strings {
  const layers = [given, own].map(
    (layer) => new Map(Object.entries(layer).map(([tag, catalog]) => [tag.toLowerCase(), catalog])),
  );
  const found = chain.map((at) => ({
    at,
    catalogs: layers.map((layer) => layer.get(at.toLowerCase())).filter((c) => c !== undefined),
  }));
  const shown = found.find(({ catalogs }) => catalogs.some((c) => Object.keys(c).length > 0));
  const locale = shown?.at ?? 'en';
  const userLocale = chain[0] ?? locale;
  const plurals = cached((at) => new Intl.PluralRules(at));
  const numbers = new Intl.NumberFormat(userLocale);
  const missing = new Set<string>();
  return {
    locale,
    userLocale,
    dir: direction(locale),
    text(name, values = {}) {
      for (const { at, catalogs } of found) {
        for (const catalog of catalogs) {
          const message = Object.hasOwn(catalog, name) ? catalog[name] : undefined;
          if (message !== undefined) {
            const text = typeof message === 'string' ? message : form(message, plurals(at), values);
            return fill(text, numbers, values);
          }
        }
      }
      if (!missing.has(name)) {
        missing.add(name);
        console.warn(`Qordia: no string is named ${name}`);
      }
      return name;
    },
  };
}

/** What `make` makes for each locale, made once. */
function cached<T>(make: (locale: string) => T): (locale: string) => T {
  const made = new Map<string, T>();
  return (locale) => {
    const known = made.get(locale) ?? make(locale);
    made.set(locale, known);
    return known;
  };
}

/** The form of `plural` that `rules` pick for the number in `values.count`, else `other`. */
function form(plural: Plural, rules: Intl.PluralRules, values: Values): string {
  const count = values['count'];
  return (typeof count === 'number' ? plural[rules.select(count)] : undefined) ?? plural.other;
}

/** `text` with each placeholder that `values` has filled, a number as `numbers` writes it. */
function fill(text: string, numbers: Intl.NumberFormat, values: Values): string {
  return text.replace(PLACEHOLDER, (placeholder, name: string) => {
    const value = Object.hasOwn(values, name) ? values[name] : undefined;
    if (value === undefined) {
      return placeholder;
    }
    return typeof value === 'number' ? numbers.format(value) : value;
  });
}
