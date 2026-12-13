import { describe, expect, it } from 'vitest';

import { cssVar } from './index.js';

describe('@qordia/theme', () => {
  it("gives each contract token's custom property", () => {
    expect(cssVar('color.textMuted')).toBe('--q-color-text-muted');
    expect(cssVar('chrome.titleBar.background')).toBe('--q-chrome-title-bar-background');
  });
});
