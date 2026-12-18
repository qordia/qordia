/** Prints `text`, and exits with 1 unless `ok`, as with 1 if anything before failed. */
export function report(text: string, ok: boolean): void {
  console.log(text);
  if (!ok) process.exitCode = 1;
}
