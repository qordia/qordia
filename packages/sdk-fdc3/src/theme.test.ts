// @vitest-environment happy-dom
import type { Connection, DeskEvent, ThemeState } from '@qordia/protocol';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { type LayeredSheet, stubLayeredSheets } from './sheet.fixture';
import { type Font, installFonts, installTheme } from './theme';

/** A connection whose `get_theme` answers with what `answer` gives, and whose watcher the test
 * calls. */
function connected(answer: () => Promise<Partial<ThemeState>>): {
  connection: Connection;
  hear: (event: DeskEvent) => void;
  watch: ReturnType<typeof vi.fn>;
} {
  let watcher: (event: DeskEvent) => void = () => undefined;
  const watch = vi.fn((handler: (event: DeskEvent) => void) => {
    watcher = handler;
    return Promise.resolve({ unsubscribe: () => Promise.resolve() });
  });
  const connection = { invoke: vi.fn(answer), watch } as unknown as Connection;
  const hear = (event: DeskEvent): void => {
    watcher(event);
  };
  return { connection, hear, watch };
}

function answering(variables: Record<string, string>): () => Promise<Partial<ThemeState>> {
  return () => Promise.resolve({ variables });
}

function shown(sheets: LayeredSheet[], name: string): string {
  return sheets[0]?.root.style.getPropertyValue(name) ?? '';
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  document.adoptedStyleSheets = [];
});

describe('the theme on a page', () => {
  it('sets the variables in a layer below the page, and keeps the page its own sheets', async () => {
    const own = new CSSStyleSheet();
    const sheets = stubLayeredSheets();
    document.adoptedStyleSheets = [own];
    const { connection } = connected(answering({ '--q-color-text': '#111' }));

    installTheme(document, connection, { '--q-color-text': '#111' });

    expect(sheets[0]?.text).toBe('@layer qordia.theme { :root {} }');
    expect(document.adoptedStyleSheets).toEqual([own, sheets[0]]);
    expect(shown(sheets, '--q-color-text')).toBe('#111');
    await vi.waitFor(() => {
      expect(connection.invoke).toHaveBeenCalledWith('get_theme', {});
    });
  });

  it('takes the look the desk shows now, as after a reload once the mode changed', async () => {
    const sheets = stubLayeredSheets();
    const { connection } = connected(answering({ '--q-color-text': '#eee' }));

    installTheme(document, connection, { '--q-color-text': '#111', '--q-old': '1px' });

    await vi.waitFor(() => {
      expect(shown(sheets, '--q-color-text')).toBe('#eee');
    });
    expect(shown(sheets, '--q-old')).toBe('');
  });

  it('follows each change, and drops an answer older than one', async () => {
    const sheets = stubLayeredSheets();
    let answer: (state: Partial<ThemeState>) => void = () => undefined;
    const late = new Promise<Partial<ThemeState>>((resolve) => (answer = resolve));
    const { connection, hear } = connected(() => late);
    installTheme(document, connection, { '--q-color-text': '#111' });
    await vi.waitFor(() => {
      expect(connection.invoke).toHaveBeenCalled();
    });

    hear({ type: 'window.focused' } as unknown as DeskEvent);
    hear({ type: 'theme.changed', theme: { variables: { '--q-color-text': '#222' } } } as never);
    expect(shown(sheets, '--q-color-text')).toBe('#222');
    answer({ variables: { '--q-color-text': '#111' } });
    await late;
    await Promise.resolve();
    expect(shown(sheets, '--q-color-text')).toBe('#222');
  });

  it('keeps the theme it opened with when it cannot follow the desk', async () => {
    const sheets = stubLayeredSheets();
    const warned = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    const { connection } = connected(() => Promise.reject(new Error('gone')));

    installTheme(document, connection, { '--q-color-text': '#111' });

    await vi.waitFor(() => {
      expect(warned).toHaveBeenCalledOnce();
    });
    expect(shown(sheets, '--q-color-text')).toBe('#111');
  });
});

describe('the theme in an older browser', () => {
  it('does nothing in a browser without stylesheets a script makes', () => {
    const sheets = stubLayeredSheets();
    const { connection, watch } = connected(answering({}));

    installTheme({} as Document, connection, { '--q-color-text': '#111' });

    expect(sheets).toEqual([]);
    expect(watch).not.toHaveBeenCalled();
  });

  it('does nothing in a browser without cascade layers', () => {
    stubLayeredSheets(false);
    const { connection, watch } = connected(answering({}));

    installTheme(document, connection, { '--q-color-text': '#111' });

    expect(document.adoptedStyleSheets).toEqual([]);
    expect(watch).not.toHaveBeenCalled();
  });
});

describe("the theme's fonts", () => {
  const acme: Font = {
    family: 'Acme Sans (acme.brand)',
    src: 'http://qordia-theme.localhost/assets/acme%20sans.woff2',
    weight: '400 700',
    style: 'italic',
  };

  it("adds each to the page's fonts as a face of the renamed family", () => {
    const faces: unknown[] = [];
    vi.stubGlobal(
      'FontFace',
      class {
        constructor(
          readonly family: string,
          readonly source: string,
          readonly descriptors: FontFaceDescriptors,
        ) {}
      },
    );
    const page = { fonts: { add: (face: unknown) => faces.push(face) } } as unknown as Document;

    installFonts(page, [acme]);

    expect(faces).toEqual([
      {
        family: 'Acme Sans (acme.brand)',
        source: 'url("http://qordia-theme.localhost/assets/acme%20sans.woff2")',
        descriptors: { weight: '400 700', style: 'italic' },
      },
    ]);
  });

  it('adds none in a browser without script-made faces', () => {
    vi.stubGlobal('FontFace', undefined);
    const add = vi.fn();

    installFonts({ fonts: { add } } as unknown as Document, [acme]);

    expect(add).not.toHaveBeenCalled();
  });
});
