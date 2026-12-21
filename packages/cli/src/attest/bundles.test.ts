import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { newFolders, writeFiles } from '../desk.fixture';
import { fromFile } from './bundles';

const folder = newFolders('bundles');

describe('a file of bundles', () => {
  it('holds one a line', async () => {
    const root = folder();
    writeFiles(root, { 'lines.jsonl': '{"mediaType":"a"}\n{"mediaType":"b"}\n\n' });
    expect(await fromFile(join(root, 'lines.jsonl'))).toEqual([
      { mediaType: 'a' },
      { mediaType: 'b' },
    ]);
  });
});
