import { afterEach, expect, it, vi } from 'vitest';

import { ask } from './ask';

afterEach(() => {
  vi.restoreAllMocks();
  process.exitCode = undefined;
});

it('gives the runtime its input, prints what it says and exits as it does', () => {
  const said = vi.spyOn(process.stderr, 'write').mockImplementation(() => true);
  const program = `
    let given = '';
    process.stdin.on('data', (part) => (given += part)).on('end', () => {
      console.error('got ' + given);
      process.exitCode = 3;
    });`;

  ask(process.execPath, ['-e', program], { minutes: 1, input: 'sk-1' });

  expect(said).toHaveBeenCalledWith('got sk-1\n');
  expect(process.exitCode).toBe(3);
});

it('gives up on a runtime that does not end', () => {
  const never = ['-e', 'setInterval(() => undefined, 1000)'];

  expect(() => {
    ask(process.execPath, never, { minutes: 1 / 60 });
  }).toThrow('the runtime was not done');
});
