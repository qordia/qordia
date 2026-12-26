import { describe, expect, it } from 'vitest';

import { QordiaError } from './error';

describe('QordiaError.from', () => {
  it('keeps the code, message and details of a platform error', () => {
    const details = { path: '/apps/0' };
    const error = QordiaError.from({ code: 'not_found', message: 'no such window', details });

    expect(error).toBeInstanceOf(Error);
    expect(error).toMatchObject({ code: 'not_found', message: 'no such window', details });
  });

  it('returns a QordiaError as it is', () => {
    const error = new QordiaError({ code: 'conflict', message: 'taken' });

    expect(QordiaError.from(error)).toBe(error);
    expect(error.details).toEqual({});
  });

  it("takes the preload's copy of a QordiaError", () => {
    const copy = Object.assign(new Error('gone'), { name: 'QordiaError', code: 'not_found' });

    expect(QordiaError.from(copy)).toMatchObject({ code: 'not_found', message: 'gone' });
  });

  it('finds the one behind an error that wraps it', () => {
    const cause = new QordiaError({ code: 'unavailable', message: 'the desk is away' });
    const wrapped = new Error('no tools', { cause: new TypeError('failed', { cause }) });

    expect(QordiaError.from(wrapped)).toBe(cause);
    const endless = new Error('round');
    endless.cause = endless;
    expect(QordiaError.from(endless).code).toBe('internal');
  });

  const node = Object.assign(new Error('missing file'), { code: 'ENOENT' });
  it.each(['lost', new Error('lost'), node, null])('reports %s as internal', (thrown) => {
    expect(QordiaError.from(thrown).code).toBe('internal');
  });
});
