import type { Command } from 'commander';

import { auditFolder, verifyAudit } from '../audit';
import { report } from './report';

export function auditCommands(program: Command): void {
  program
    .command('audit')
    .description("Check the runtime's audit files.")
    .command('verify')
    .argument('[paths...]', "files or folders; by default, this computer's audit folder")
    .description(
      "Checks that the runtime's audit files are whole: that no line was changed, removed, added " +
        'or moved. Exits with 1 if not.',
    )
    .action((paths: string[]) => {
      verify(paths.length > 0 ? paths : [auditFolder()]);
    });
}

/** Prints what `qordia audit verify` finds in `paths`. */
function verify(paths: string[]): void {
  const { runs, records, findings } = verifyAudit(paths);
  const lines = findings.map(
    ({ file, line, problem, broken }) =>
      `${broken ? 'Broken' : 'Note'}: ${file}:${String(line)}: ${problem}`,
  );
  const broken = findings.some((finding) => finding.broken);
  const whole = broken ? 'a chain is broken' : 'every chain is whole';
  lines.push(`${String(records)} records in ${String(runs)} runs: ${whole}.`);
  report(lines.join('\n'), !broken);
}
