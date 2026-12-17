#!/usr/bin/env node
// `qordia manifest keygen` and `qordia manifest sign`, which make the keys and signatures of
// signed desks, `qordia audit verify`, which checks the runtime's audit files, and
// `qordia theme validate`, `qordia theme new`, `qordia theme preview` and `qordia add theme`, which
// check, start, show and add a theme, and `qordia extension pack`, which writes the npm packages of
// an extension's binaries. Only the public part of a key is ever printed.
import { spawn } from 'node:child_process';
import { parseArgs } from 'node:util';

import { addTheme } from './add';
import { auditFolder, verifyAudit } from './audit';
import { packExtension } from './extension';
import { previewTheme } from './preview';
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
  qordia theme preview [<folder>] [--port <port>] [--no-open]
      Checks the theme in folder, by default this one, as theme validate does, then serves on this
      computer a gallery of Qordia's own modules in it, in light, dark and high contrast, and opens
      it in the browser. A theme the desk would not load is not served, and the command exits
      with 1. It serves until stopped with Ctrl+C.
  qordia add theme <package> [--manifest <qordia.json>]
      Checks the one version of the theme npm's registry lists as theme validate checks a folder,
      then installs it where npm keeps the packages of the desk whose manifest it names, by default
      qordia.json here, with no install script run, and names it in the manifest's theme.source. A
      theme the runtime would refuse changes nothing, and the command exits with 1. <package> is a
      package's name, with a version or a tag if any.
  qordia extension pack [<folder>] --bin <platform>=<file>... --out <folder>
      Writes into --out the npm packages of the extension in folder, by default this one, whose
      program is a binary: one for each --bin, which npm installs only on its platform, Node.js's
      name for it such as win32-x64, then the extension's own, which lists them as optional
      dependencies and names them in its qordia-module.json. Publish them in the order printed.`;

const args = parsed();
const [group, command, ...operands] = args?.positionals ?? [];
const [file] = operands;
const key = args?.values.key;
const place = args?.values.for;
const manifest = args?.values.manifest;
const port = args?.values.port;
const shown = args?.values['no-open'] !== true;
const { bin: bins, out } = args?.values ?? {};
const signing = key !== undefined || place !== undefined;
const packing = bins !== undefined || out !== undefined;
const plain = !signing && !packing && manifest === undefined && port === undefined && shown;

try {
  if (group === 'theme' && command === 'validate' && plain && operands.length <= 1) {
    const { text, passed } = await checkTheme(file ?? '.');
    report(text, passed);
  } else if (
    group === 'theme' &&
    command === 'preview' &&
    !signing &&
    !packing &&
    manifest === undefined
  ) {
    await preview(operands);
  } else if (group === 'theme' && command === 'new' && plain && operands.length === 1) {
    console.log(`Wrote the theme ${await newTheme(String(file))} in ${String(file)}.`);
  } else if (
    group === 'add' &&
    command === 'theme' &&
    !signing &&
    !packing &&
    operands.length === 1
  ) {
    const { text, added } = await addTheme(String(file), manifest ?? 'qordia.json');
    report(text, added);
  } else if (group === 'extension' && command === 'pack' && operands.length <= 1) {
    await pack(file ?? '.', bins ?? [], out);
  } else if (group === 'audit' && command === 'verify' && plain) {
    verify(operands.length > 0 ? operands : [auditFolder()]);
  } else if (group !== 'manifest' || file === undefined || operands.length > 1) {
    usage();
  } else if (manifest !== undefined || packing) {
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

/** Writes the packages of the extension in `folder` that hold `bins`, `<platform>=<file>`, into `to`. */
async function pack(folder: string, bins: string[], to: string | undefined): Promise<void> {
  const binaries = bins.map((bin) => {
    const at = bin.indexOf('=');
    return at < 0
      ? { platform: '', file: bin }
      : { platform: bin.slice(0, at), file: bin.slice(at + 1) };
  });
  const others = signing || manifest !== undefined || port !== undefined || !shown;
  if (
    to === undefined ||
    binaries.length === 0 ||
    binaries.some(({ platform }) => !platform) ||
    others
  ) {
    usage();
    return;
  }
  const written = await packExtension(folder, binaries, to);
  console.log(`Wrote ${String(written.length)} packages. Publish them in this order:`);
  console.log(written.map((each) => `  npm publish ${each}`).join('\n'));
}

/** Serves the preview of the theme in the folder `operands` names, until stopped. */
async function preview(operands: string[]): Promise<void> {
  const at = port === undefined ? 0 : Number(port);
  if (operands.length > 1 || !Number.isInteger(at) || at < 0 || at > 65535) {
    usage();
    return;
  }
  const { text, url } = await previewTheme(operands[0] ?? '.', { port: at });
  report(text, url !== undefined);
  if (url !== undefined && shown) {
    openBrowser(url);
  }
}

/** Opens `url` in the user's browser, with no shell, which would read more into it. */
function openBrowser(url: string): void {
  const opener = { win32: 'explorer.exe', darwin: 'open' }[process.platform as string];
  const child = spawn(opener ?? 'xdg-open', [url], { stdio: 'ignore', detached: true });
  child.on('error', () => {
    console.log(`Open ${url} in your browser.`);
  });
  child.unref();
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
    const options = {
      key: string,
      for: string,
      manifest: string,
      port: string,
      'no-open': { type: 'boolean' },
      bin: { type: 'string', multiple: true },
      out: string,
    } as const;
    return parseArgs({ allowPositionals: true, options });
  } catch {
    return undefined;
  }
}

function usage(): void {
  console.error(USAGE);
  process.exitCode = 2;
}
