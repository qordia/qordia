#!/usr/bin/env node
// `qordia manifest keygen` and `qordia manifest sign`, which make the keys and signatures of
// signed desks, `qordia audit verify`, which checks the runtime's audit files, and
// `qordia theme validate`, `qordia theme new` and `qordia add theme`, which check, start and add a
// theme. Only the public part of a key is ever printed.
import { parseArgs } from 'node:util';

import { addTheme } from './add';
import { auditFolder, verifyAudit } from './audit';
import { signDesk, writeKey } from './sign';
import { checkTheme, newTheme } from './theme';

const USAGE = `Usage:
  qordia manifest keygen <key.pem>
      Writes a new signing key to key.pem, which must not exist yet, and prints its public part:
      the line to add to the ManifestSigningKeys policy. Keep key.pem secret, out of any repository.
  qordia manifest sign --key <key.pem> --for <url> <qordia.json>
      Writes qordia.json.jws, the signature of qordia.json for a desk that loads from <url>: the
      folder it is in, ending in /, or its own URL. A desk on this computer is a file URL of its
      real path, such as file:///C:/Desks/trading/.
  qordia audit verify [<file or folder>...]
      Checks that the runtime's audit files are whole: that no line was changed, removed, added
      or moved. By default, the files in this computer's audit folder. Exits with 1 if not.
  qordia theme validate [<folder>]
      Checks the theme in folder, by default this one, as the runtime does: it holds no code, its
      tokens resolve and fill Qordia's theme contract in each of its modes, and its text has WCAG
      2.2 AA contrast. Exits with 1 if not.
  qordia theme new <folder>
      Writes a theme to start from in folder, which must be new or empty: Qordia's default theme,
      with the id and the name of the folder's name.
  qordia add theme <package> [--manifest <qordia.json>]
      Checks the one version of the theme npm's registry lists as theme validate checks a folder,
      then installs it where npm keeps the packages of the desk whose manifest it names, by default
      qordia.json here, with no install script run, and names it in the manifest's theme.source. A
      theme the runtime would refuse changes nothing, and the command exits with 1. <package> is a
      package's name, with a version or a tag if any.`;

const args = parsed();
const [group, command, ...operands] = args?.positionals ?? [];
const [file] = operands;
const key = args?.values.key;
const place = args?.values.for;
const manifest = args?.values.manifest;
const signing = key !== undefined || place !== undefined;
const plain = !signing && manifest === undefined;

try {
  if (group === 'theme' && command === 'validate' && plain && operands.length <= 1) {
    const { text, passed } = await checkTheme(file ?? '.');
    report(text, passed);
  } else if (group === 'theme' && command === 'new' && plain && operands.length === 1) {
    console.log(`Wrote the theme ${await newTheme(String(file))} in ${String(file)}.`);
  } else if (group === 'add' && command === 'theme' && !signing && operands.length === 1) {
    const { text, added } = await addTheme(String(file), manifest ?? 'qordia.json');
    report(text, added);
  } else if (group === 'audit' && command === 'verify' && plain) {
    verify(operands.length > 0 ? operands : [auditFolder()]);
  } else if (group !== 'manifest' || file === undefined || operands.length > 1) {
    usage();
  } else if (manifest !== undefined) {
    usage();
  } else if (command === 'keygen' && !signing) {
    console.log(writeKey(file));
  } else if (command === 'sign' && key !== undefined && place !== undefined) {
    console.log(`Wrote ${signDesk(key, place, file)}`);
  } else {
    usage();
  }
} catch (error) {
  console.error(`qordia ${String(group)} ${String(command)}: ${(error as Error).message}`);
  process.exitCode = 1;
}

/** Prints what `qordia audit verify` finds in `paths`. */
function verify(paths: string[]): void {
  const { runs, records, findings } = verifyAudit(paths);
  for (const { file, line, problem, broken } of findings) {
    console.log(`${broken ? 'Broken' : 'Note'}: ${file}:${String(line)}: ${problem}`);
  }
  const broken = findings.some((finding) => finding.broken);
  const whole = broken ? 'a chain is broken' : 'every chain is whole';
  console.log(`${String(records)} records in ${String(runs)} runs: ${whole}.`);
  process.exitCode = broken ? 1 : 0;
}

/** Prints `text`, and exits with 1 unless `ok`. */
function report(text: string, ok: boolean): void {
  console.log(text);
  process.exitCode = ok ? 0 : 1;
}

/** The arguments, or `undefined` for an option the commands do not have. */
function parsed() {
  try {
    const string = { type: 'string' } as const;
    const options = { key: string, for: string, manifest: string };
    return parseArgs({ allowPositionals: true, options });
  } catch {
    return undefined;
  }
}

function usage(): void {
  console.error(USAGE);
  process.exitCode = 2;
}
