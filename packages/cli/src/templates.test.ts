import { existsSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { filled, templateFolder } from './templates';

describe('the templates the CLI writes from', () => {
  it('are found by name, and one it does not have is told', () => {
    expect(existsSync(join(templateFolder('desk'), 'qordia.json'))).toBe(true);
    expect(() => templateFolder('nothing-like-it')).toThrow(
      /this qordia CLI has no template nothing-like-it: install it again/,
    );
  });

  it('are filled at each placeholder, and have none that nothing fills', () => {
    const fill = filled({ name: 'blotter' });
    expect(fill('{{name}}/{{name}}')).toBe('blotter/blotter');
    expect(() => fill('{{title}}')).toThrow('the template has {{title}}, which nothing fills');
  });
});
