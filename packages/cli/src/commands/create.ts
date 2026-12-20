import { resolve } from 'node:path';
import { createInterface } from 'node:readline/promises';

import { Option, type Command } from 'commander';

import { DEFAULT_FRAMEWORK, FRAMEWORKS, createDesk, type Framework } from '../create';
import { npmShown } from '../npm';

const NAMES = Object.keys(FRAMEWORKS) as Framework[];

export function createCommands(program: Command): void {
  program
    .command('create')
    .argument('[folder]', "the new desk's folder, whose name is the desk's id")
    .addOption(
      new Option('--template <framework>', "the framework of the desk's apps").choices(NAMES),
    )
    .option('--no-install', 'do not install its packages with npm')
    .description(
      'Makes a desk with two apps, linked over FDC3: pick an instrument in one, and the other ' +
        'shows it. Then installs its packages, and says how to start it.',
    )
    .action(
      async (given: string | undefined, options: { template?: Framework; install: boolean }) => {
        const folder = given ?? (await ask("What is the desk's folder called?", 'my-desk'));
        const framework =
          options.template ??
          frameworkOf(await ask(`Its apps in ${NAMES.join(', ')}?`, DEFAULT_FRAMEWORK));
        await createDesk(resolve(folder), framework);
        console.log(`Made the desk ${folder}, with two linked apps in ${framework}.`);
        if (options.install) await npmShown(['install'], resolve(folder));
        const install = options.install ? '' : '  npm install\n';
        console.log(`Start it:\n  cd ${folder}\n${install}  npm run dev`);
      },
    );
}

function frameworkOf(answer: string): Framework {
  if (answer in FRAMEWORKS) return answer as Framework;
  throw new Error(`${answer} is not one of ${NAMES.join(', ')}`);
}

/** The answer to `question` in a terminal, or else `fallback`. */
async function ask(question: string, fallback: string): Promise<string> {
  if (!process.stdin.isTTY) return fallback;
  const terminal = createInterface({ input: process.stdin, output: process.stdout });
  try {
    const answer = (await terminal.question(`${question} (${fallback}) `)).trim();
    return answer === '' ? fallback : answer;
  } finally {
    terminal.close();
  }
}
