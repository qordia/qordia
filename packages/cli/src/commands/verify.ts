import { basename } from 'node:path';

import type { Command } from 'commander';

import { type Verified, verifier } from '../attest/verify';
import { report } from './report';

export function verifyCommands(program: Command): void {
  program
    .command('verify')
    .argument('<files...>', 'files of a Qordia release, such as an MSI, or npm packages of Qordia')
    .option(
      '--bundle <file>',
      "the attestations to check them against, as a release's attestations.jsonl, and not GitHub's",
    )
    .option(
      '--source-ref <ref>',
      'the ref they must be built from, such as refs/tags/v0.2.0; any tag v<version> by default',
    )
    .description(
      "Checks that Qordia's Release workflow built each file on GitHub's runners, as its " +
        'provenance, signed through Sigstore, says, and lists the SBOMs that describe it. ' +
        'Exits with 1 if any is not.',
    )
    .action(async (files: string[], options: { bundle?: string; sourceRef?: string }) => {
      const check = await verifier({ bundles: options.bundle, ref: options.sourceRef });
      for (const file of files) {
        try {
          report(said(file, await check(file)), true);
        } catch (error) {
          report(`${basename(file)}: ${(error as Error).message}`, false);
        }
      }
    });
}

/** What the attestations of `file` say of it. */
function said(file: string, { digest, built, sboms }: Verified): string {
  const lines = [
    `${basename(file)} (SHA-256 ${digest}) was built by Qordia's Release workflow from ` +
      `${built.ref}, commit ${built.commit}, in ${built.run}.`,
    ...sboms.map(
      (sbom) =>
        `SBOM: ${sbom.name}, CycloneDX ${sbom.specVersion}, ${String(sbom.components)} components.`,
    ),
  ];
  if (sboms.length === 0) lines.push('No SBOM describes it.');
  return lines.join('\n');
}
