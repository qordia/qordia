import { spawnSync } from 'node:child_process';

/**
 * Has the runtime `program` do one thing that `args` ask for, opening no desk, with `input` on its
 * stdin, and prints what it says of it. It exits as the runtime does. Throws once `minutes` pass.
 */
export function ask(
  program: string,
  args: readonly string[],
  { minutes, input = '' }: { minutes: number; input?: string | undefined },
): void {
  // With stderr a pipe, the runtime, a windowed program on Windows, answers there, not in a dialog.
  const ran = spawnSync(program, args, {
    encoding: 'utf8',
    input,
    stdio: ['pipe', 'ignore', 'pipe'],
    timeout: minutes * 60_000,
  });
  if ((ran.error as NodeJS.ErrnoException | undefined)?.code === 'ETIMEDOUT') {
    throw new Error(`the runtime was not done in ${String(minutes)} minutes`);
  }
  if (ran.error !== undefined) throw ran.error;
  process.stderr.write(ran.stderr);
  if (ran.signal !== null) throw new Error(`the runtime was ended by ${ran.signal}`);
  process.exitCode = ran.status ?? 1;
}
