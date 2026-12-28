// `node tools/openssl.mjs`: builds the OpenSSL that SQLCipher uses, once, and prints the environment
// that has cargo use it, as `NAME=value` lines. Cargo would build it again for each set of packages
// and each target folder, at a quarter of an hour a time. Windows only, as no other system's builds
// take as long. It finds the source and how to build it as cargo does, so it is the OpenSSL of a
// release.
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, globSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';

const PACKAGE = /name = "openssl-src"\nversion = "([^"]+)"/;

const version = PACKAGE.exec(readFileSync('Cargo.lock', 'utf8'))?.[1];
if (version === undefined) throw new Error('Cargo.lock has no openssl-src');
const built = resolve('target/openssl', version);
// Not the folder alone: CI's cache of `target` keeps it with its files gone.
if (!existsSync(join(built, 'include/openssl/opensslv.h'))) {
  rmSync(built, { recursive: true, force: true });
  const target = resolve('target/openssl/build');
  const unset = { OPENSSL_DIR: undefined, OPENSSL_NO_VENDOR: undefined, OPENSSL_STATIC: undefined };
  execFileSync('cargo', ['build', '--package', 'openssl-sys', '--target-dir', target], {
    // To stderr, as stdout is for the environment.
    stdio: ['ignore', 2, 2],
    env: { ...process.env, ...unset },
  });
  const [install, ...others] = globSync(
    `${target}/debug/build/openssl-sys-*/out/openssl-build/install`,
  );
  if (install === undefined || others.length > 0) throw new Error('cargo built no one OpenSSL');
  // In two steps, so that a copy that fails part way does not count as built.
  cpSync(install, `${built}.new`, { recursive: true });
  renameSync(`${built}.new`, built);
  rmSync(target, { recursive: true });
}
console.log(`OPENSSL_DIR=${built}\nOPENSSL_NO_VENDOR=1\nOPENSSL_STATIC=1`);
