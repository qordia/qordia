/**
 * The programs the CLI starts: the runtime and dev servers. Each is stopped with every process it
 * started, as Ctrl+C in a terminal would; on Windows, ending a program alone leaves its own.
 */
import { spawn, spawnSync, type StdioOptions } from 'node:child_process';

/** A program the CLI started. */
export interface Started {
  /** Its exit code, once it ends. */
  readonly ended: Promise<number>;
  readonly stop: () => Promise<void>;
}

interface StartOptions {
  readonly cwd?: string;
  readonly stdio?: StdioOptions;
  /** Its environment, this one's unless given. */
  readonly env?: NodeJS.ProcessEnv;
}

/** Starts `program` with `args`; elsewhere than on Windows in a process group of its own. */
export function start(
  program: string,
  args: readonly string[],
  options: StartOptions = {},
): Started {
  const child = spawn(program, args, {
    cwd: options.cwd,
    env: options.env,
    stdio: options.stdio ?? 'inherit',
    detached: process.platform !== 'win32',
  });
  const ended = new Promise<number>((resolve, reject) => {
    child.once('error', reject);
    child.once('exit', (code) => {
      resolve(code ?? 1);
    });
  });
  const stop = async (): Promise<void> => {
    if (child.exitCode !== null || child.signalCode !== null || child.pid === undefined) return;
    if (process.platform === 'win32') {
      spawnSync('taskkill', ['/T', '/F', '/PID', String(child.pid)], { stdio: 'ignore' });
    } else {
      process.kill(-child.pid, 'SIGTERM');
    }
    await ended.catch(() => undefined);
  };
  return { ended, stop };
}

/**
 * Waits until one of `started` ends, or Ctrl+C, then stops them all. Gives the exit code of the one
 * that ended, or 0 after Ctrl+C.
 */
export async function untilOneEnds(started: readonly Started[]): Promise<number> {
  let stopped: () => void = () => undefined;
  const interrupted = new Promise<number>((resolve) => {
    stopped = () => {
      resolve(0);
    };
  });
  // Heard until all have stopped: npx passes on to the CLI the signal its group had, and where sh
  // runs no process of its own, as on macOS, the second would end the CLI before them.
  process.on('SIGINT', stopped);
  process.on('SIGTERM', stopped);
  try {
    return await Promise.race([interrupted, ...started.map((each) => each.ended)]);
  } finally {
    await Promise.all(started.map((each) => each.stop()));
    process.off('SIGINT', stopped);
    process.off('SIGTERM', stopped);
  }
}
