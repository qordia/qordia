import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from './desk.fixture';
import { validateDesk, validatePolicy, validation } from './validate';

const newFolder = newFolders('validate');

/** Writes `files`, by their paths, into a new folder, and gives the path of the first. */
function write(files: Record<string, string>): string {
  const folder = newFolder();
  writeFiles(folder, files);
  return join(folder, Object.keys(files)[0] ?? '');
}

const APP =
  '{ "appId": "a", "title": "A", "type": "web", "details": { "url": "https://a.example/" } }';

describe('qordia validate', () => {
  it('tells a problem of the manifest by line and column, with its fix and docs', async () => {
    const manifest = write({
      'qordia.json': `{
  "platform": { "id": "my-desk", "name": "My Desk" },
  "apps": [
    ${APP},
    { "appId": "b", "title": "B", "type": "web", "details": { "url": "http://b.example/" } }
  ]
}
`,
    });
    const [problem] = await validateDesk(manifest);
    expect(problem).toMatch(/qordia\.json:5:\d+: apps\[1\]\.details\.url: /);
    expect(problem).toMatch(/\n {2}fix: .*\n {2}see https:\/\/qordia\.app\/docs\/manifest#apps$/);
  });

  it("checks the manifest of each module in the desk's folders", async () => {
    const manifest = write({
      'qordia.json': `{
  "platform": { "id": "my-desk", "name": "My Desk" },
  "apps": [${APP}],
  "modules": [{ "source": "./modules/log" }, { "source": "./modules/gone" }]
}
`,
      'modules/log/qordia-module.json':
        '{\n  "id": "Log",\n  "version": "1.0.0",\n  "engine": "*",\n  "title": "Log"\n}\n',
    });
    const problems = await validateDesk(manifest);
    expect(problems[0]).toMatch(/qordia-module\.json:2:3: id: .*\n[^]*docs\/modules#the-manifest/);
    expect(problems.at(-1)).toMatch(
      /qordia\.json:4:\d+: modules\[1\]\.source: .*gone.* is not there/,
    );
  });

  it('finds nothing wrong with a desk that has no problems', async () => {
    const manifest = write({
      'qordia.json': `{ "platform": { "id": "d", "name": "D" }, "apps": [${APP}] }`,
    });
    expect(await validateDesk(manifest)).toEqual([]);
    expect(await validation({ manifest })).toEqual({
      ok: true,
      problems: [],
      settings: [],
      text: `${manifest} has no problems.`,
    });
  });

  it('says what tells whether the native apps of a desk start', async () => {
    const manifest = write({
      'qordia.json': `{
  "platform": { "id": "d", "name": "D" },
  "apps": [{ "appId": "excel", "title": "Excel", "type": "native", "details": { "path": "excel.exe" } }]
}
`,
    });
    const { ok, text } = await validation({ manifest });
    expect(ok).toBe(true);
    expect(text).toMatch(/has no problems\.\n.*qordia doctor/);
  });
});

describe('qordia validate --policy', () => {
  it('says what each setting does, and where each problem is', async () => {
    const policy = write({
      'policy.json': '{\n  "BridgeEnabled": false,\n  "DevToolsEnabld": false\n}\n',
    });
    const { problems, settings } = await validatePolicy(policy);
    expect(problems).toHaveLength(1);
    expect(problems[0]).toMatch(/policy\.json:3:3: DevToolsEnabld: Qordia has no such setting/);
    expect(problems[0]).toMatch(/see https:\/\/qordia\.app\/docs\/policy#settings$/);
    expect(settings).toHaveLength(1);
    expect(settings[0]).toMatch(/^BridgeEnabled: .{20}/);
    const good = await validatePolicy(write({ 'policy.json': '{ "BridgeEnabled": false }' }));
    expect(good.problems).toEqual([]);
    const empty = write({ 'policy.json': '{}' });
    const { text } = await validation({ manifest: 'qordia.json', policy: empty });
    expect(text).toBe(`${empty} sets:\nIt sets nothing Qordia knows.`);
  });
});
