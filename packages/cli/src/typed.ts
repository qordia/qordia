import { createInterface } from 'node:readline/promises';
import { Writable } from 'node:stream';
import { text } from 'node:stream/consumers';

/** The key that somebody types, unseen, once `question` asks for it, or that a pipe gives. */
export async function typed(question: string): Promise<string> {
  if (!process.stdin.isTTY) return text(process.stdin);
  const unseen = new Writable({
    write: (_chunk, _encoding, done) => {
      done();
    },
  });
  const lines = createInterface({ input: process.stdin, output: unseen, terminal: true });
  const stop = new AbortController();
  lines.once('SIGINT', () => {
    stop.abort();
  });
  process.stderr.write(question);
  try {
    return await lines.question('', { signal: stop.signal });
  } catch (error) {
    throw stop.signal.aborted ? new Error('no key was given') : error;
  } finally {
    lines.close();
    process.stderr.write('\n');
  }
}
