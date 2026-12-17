import { existsSync } from 'node:fs';

import type { Command } from 'commander';

import { deskManifest } from '../desk';
import { doctor } from '../doctor';
import { report } from './report';

export function doctorCommands(program: Command): void {
  program
    .command('doctor')
    .option('--manifest <file>', "the desk's manifest, if there is one", 'qordia.json')
    .description(
      'Checks what desks need on this computer: Node.js, the proxy and certificate authorities ' +
        'downloads use, WebView2 on Windows, the runtime the desk names with its signature and ' +
        "the hash of each of its files, and the desk's manifest. It says the fix of each that " +
        'fails, and exits with 1 if one does.',
    )
    .action(async (options: { manifest: string }) => {
      const desk = existsSync(options.manifest) ? deskManifest(options.manifest) : undefined;
      const findings = await doctor(desk?.runtimeVersion, desk?.manifest);
      const text = findings.map(({ ok, text }) => `${ok ? 'ok' : 'PROBLEM'}  ${text}`);
      report(
        text.join('\n'),
        findings.every(({ ok }) => ok),
      );
    });
}
