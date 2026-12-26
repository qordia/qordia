import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';
import { parse } from 'yaml';

import { filled, templateFolder } from './templates';

describe('the templates the CLI writes from', () => {
  it('are found by name, and one it does not have is told', () => {
    expect(existsSync(join(templateFolder('desk'), 'qordia.json'))).toBe(true);
    expect(() => templateFolder('nothing-like-it')).toThrow(
      /this qordia CLI has no templates\/nothing-like-it: install it again/,
    );
  });

  it('are filled at each placeholder, and have none that nothing fills', () => {
    const fill = filled({ name: 'blotter' });
    expect(fill('{{name}}/{{name}}')).toBe('blotter/blotter');
    expect(() => fill('{{title}}')).toThrow('the template has {{title}}, which nothing fills');
  });
});

describe('the skills a new desk has', () => {
  const skills = readdirSync(templateFolder('skills'));

  it.each(skills)('%s follows the specification: https://agentskills.io/specification', (skill) => {
    const folder = join(templateFolder('skills'), skill);
    const text = readFileSync(join(folder, 'SKILL.md'), 'utf8');
    const [, yaml = '', body = ''] = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/.exec(text) ?? [];
    const fields = parse(yaml) as Record<string, unknown>;
    expect(Object.keys(fields).sort()).toEqual(['description', 'license', 'name']);
    const { name, description } = fields as { name: string; description: string };
    expect(name).toMatch(/^[a-z0-9]+(?:-[a-z0-9]+)*$/);
    expect(name.length).toBeLessThanOrEqual(64);
    // Its folder's name.
    expect(name).toBe(skill);
    expect(description.length).toBeGreaterThan(0);
    expect(description.length).toBeLessThanOrEqual(1024);
    expect(body.split('\n').length).toBeLessThan(500);
    // Nothing for `qordia create` to fill.
    expect(text).not.toMatch(/\{\{\w+\}\}/);
  });
});
