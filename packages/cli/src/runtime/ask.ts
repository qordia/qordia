import { spawnSync } from 'node:child_process';

/** How long the runtime has to answer, and what it reads on its stdin. */
interface Asking {
  minutes: number;
  input?: string | undefined;
}

/**
 * Has the runtime `program` do one thing that `args` ask for, opening no desk, and prints what it says of
 * it. It exits as the runtime does. Throws if it is not done in time.
 */
export function ask(program: string, args: readonly string[], asking: Asking): void {
  const { status, stderr } = answerOf(program, args, asking);
  process.stderr.write(stderr);
  process.exitCode = status;
}

/** What the runtime `program` answers to `args`, which open no desk. Throws if it is not done in time. */
export function answerOf(
  program: string,
  args: readonly string[],
  { minutes, input = '' }: Asking,
): { status: number; stdout: string; stderr: string } {
  // With stderr a pipe, the runtime, a windowed program on Windows, answers there, not in a dialog.
  const ran = spawnSync(program, args, {
    encoding: 'utf8',
    input,
    timeout: minutes * 60_000,
  });
  if ((ran.error as NodeJS.ErrnoException | undefined)?.code === 'ETIMEDOUT') {
    throw new Error(`the runtime was not done in ${String(minutes)} minutes`);
  }
  if (ran.error !== undefined) throw ran.error;
  if (ran.signal !== null) {
    throw new Error(`the runtime was ended by ${ran.signal}: ${ran.stderr.trim()}`);
  }
  return { status: ran.status ?? 1, stdout: ran.stdout, stderr: ran.stderr };
}
