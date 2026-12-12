import { describe, expect, it } from 'vitest';

import { createStrings } from './index';

const own = {
  en: {
    pin: 'Pin',
    unpin: 'Unpin',
    files: { one: '{count} file', other: '{count} files' },
    moved: '{who} moved {count} windows',
  },
};

describe('createStrings', () => {
  it('takes each string from the first locale of the chain that has it, given before own', () => {
    const given = { fr: { pin: 'Épingler' }, 'fr-CA': { unpin: 'Désépingler' } };
    const strings = createStrings(['fr-CA', 'fr', 'en'], given, {
      ...own,
      'fr-ca': { pin: 'Épingle' },
    });

    expect(strings.text('pin')).toBe('Épingle');
    expect(strings.text('unpin')).toBe('Désépingler');
    expect(strings.text('moved', { who: 'Ana' })).toBe('Ana moved {count} windows');
    expect(strings.text('nowhere')).toBe('nowhere');
    expect(strings.text('toString')).toBe('toString');
    expect(strings.locale).toBe('fr-CA');
  });

  it('walks the chain as given, which the desk may make other than by cutting subtags', () => {
    const strings = createStrings(
      ['zh-Hans-CN', 'zh-Hans', 'zh-CN', 'zh', 'en'],
      {
        'zh-CN': { pin: '固定' },
      },
      own,
    );

    expect(strings.text('pin')).toBe('固定');
    expect(strings.locale).toBe('zh-CN');
  });

  it('picks the plural form of the locale the string is in, and writes numbers as it does', () => {
    const russian = {
      files: { one: '{count} файл', few: '{count} файла', other: '{count} файлов' },
    };

    expect(createStrings(['ru', 'en'], { ru: russian }, own).text('files', { count: 21 })).toBe(
      '21 файл',
    );
    const english = createStrings(['ru', 'en'], {}, own);
    expect(english.text('files', { count: 21 })).toBe('21 files');
    expect(english.text('files', { count: 1 })).toBe('1 file');
    expect(english.text('files')).toBe('{count} files');
    expect(english.locale).toBe('en');
    const german = createStrings(['de', 'en'], { de: { moved: '{who}: {count}' } }, own);
    expect(german.text('moved', { who: 'Ana', count: 1234.5 })).toBe('Ana: 1.234,5');
  });

  it('gives the direction of the script the locale shown is written in', () => {
    const arabic = createStrings(['ar-EG', 'ar', 'en'], { ar: { pin: 'تثبيت' } }, own);

    expect([arabic.locale, arabic.dir]).toEqual(['ar', 'rtl']);
    expect(createStrings(['he', 'en'], {}, own).dir).toBe('ltr');
    expect(createStrings(['ur'], { ur: { pin: 'پن' } }, {}).dir).toBe('rtl');
    expect(createStrings([], {}, {})).toMatchObject({ locale: 'en', dir: 'ltr' });
  });
});
