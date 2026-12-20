import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterAll, describe, expect, it } from 'vitest';

import { FRAMEWORKS, createDesk, type Framework } from './create';
import { filesBelow } from './files';
import { ownVersion } from './own';

const folder = mkdtempSync(join(tmpdir(), 'qordia-create-'));
afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

const read = (...path: string[]) => readFileSync(join(folder, ...path), 'utf8');
const json = (...path: string[]) => JSON.parse(read(...path)) as Record<string, unknown>;

describe('qordia create', () => {
  it('writes a desk, its manifest naming its id, its CLI and its runtime', async () => {
    await createDesk(join(folder, 'my-desk'), 'react');
    expect(json('my-desk', 'package.json')).toMatchObject({
      name: 'my-desk',
      devDependencies: { '@qordia/cli': `^${ownVersion()}` },
    });
    expect(json('my-desk', 'qordia.json')).toMatchObject({
      platform: { id: 'my-desk', name: 'My Desk' },
      runtime: { version: ownVersion() },
    });
    expect(read('my-desk', '.gitignore')).toContain('qordia.dev.json');
    expect(read('my-desk', 'apps', 'details', 'index.html')).toContain('<title>Details</title>');
    expect(read('my-desk', 'apps', 'watchlist', 'index.html')).toContain('src="./src/main.jsx"');
    expect(json('my-desk', 'apps', 'watchlist', 'package.json')).toMatchObject({
      name: 'watchlist',
    });
  });

  it('writes what AI coding tools read: the instructions, the skill, and how to start qordia mcp', async () => {
    await createDesk(join(folder, 'ai-desk'), 'vanilla');
    expect(read('ai-desk', 'AGENTS.md')).toMatch(/^# Ai Desk\n\nThis folder is a Qordia desk/);
    expect(read('ai-desk', 'CLAUDE.md')).toBe('@AGENTS.md\n');
    const skill = read('ai-desk', '.agents', 'skills', 'qordia-desk', 'SKILL.md');
    expect(skill).toMatch(/^---\nname: qordia-desk\n/);
    expect(read('ai-desk', '.claude', 'skills', 'qordia-desk', 'SKILL.md')).toBe(skill);
    const cli = 'node_modules/@qordia/cli/dist/cli.js';
    const server = (args: string[]) => ({
      mcpServers: { qordia: { type: 'stdio', command: 'node', args } },
    });
    expect(json('ai-desk', '.mcp.json')).toEqual(server([cli, 'mcp']));
    // Cursor may start it in another folder, so it names the desk's.
    const desk = '${workspaceFolder}';
    expect(json('ai-desk', '.cursor', 'mcp.json')).toEqual(server([`${desk}/${cli}`, 'mcp', desk]));
  });

  it.each(Object.keys(FRAMEWORKS) as Framework[])(
    'fills every placeholder of the apps in %s',
    async (framework) => {
      const desk = join(folder, `desk-${framework}`);
      await createDesk(desk, framework);
      for (const path of filesBelow(desk, 64)) {
        expect(readFileSync(join(desk, path), 'utf8'), path).not.toMatch(/\{\{\w+\}\}/);
      }
      expect(existsSync(join(desk, 'apps', 'details', 'src', FRAMEWORKS[framework]))).toBe(true);
    },
  );

  it('refuses a folder that is not empty, or whose name is no desk id', async () => {
    mkdirSync(join(folder, 'used'));
    writeFileSync(join(folder, 'used', 'notes.txt'), '');
    await expect(createDesk(join(folder, 'used'), 'vanilla')).rejects.toThrow('is not empty');
    for (const name of ['My Desk', 'my-desk-', '-desk']) {
      await expect(createDesk(join(folder, name), 'vanilla'), name).rejects.toThrow(
        'lowercase letters, digits and hyphens',
      );
    }
  });
});
