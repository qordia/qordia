import { describe, expect, it, vi } from 'vitest';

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
    const warned = vi.spyOn(console, 'warn').mockImplementation(() => undefined);
    expect([strings.text('nowhere'), strings.text('nowhere')]).toEqual(['nowhere', 'nowhere']);
    expect(strings.text('toString')).toBe('toString');
    expect(warned).toHaveBeenCalledTimes(2);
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

  it("picks the plural form of the string's locale, and writes numbers as the user's does", () => {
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
    const german = createStrings(['de-DE', 'de', 'en'], {}, own);
    expect(german.text('moved', { who: 'Ana', count: 1234.5 })).toBe('Ana moved 1.234,5 windows');
    expect([german.locale, german.userLocale]).toEqual(['en', 'de-DE']);
  });

  it('gives the direction of the script the locale shown is written in', () => {
    const arabic = createStrings(['ar-EG', 'ar', 'en'], { ar: { pin: 'تثبيت' } }, own);

    expect([arabic.locale, arabic.dir]).toEqual(['ar', 'rtl']);
    expect(createStrings(['he', 'en'], {}, own).dir).toBe('ltr');
    expect(createStrings(['ur'], { ur: { pin: 'پن' } }, {}).dir).toBe('rtl');
    expect(createStrings([], {}, {})).toMatchObject({ locale: 'en', dir: 'ltr' });
  });
});
