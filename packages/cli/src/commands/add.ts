import { dirname } from 'node:path';

import { Option, type Command } from 'commander';

import { addTheme } from '../add';
import { LANGUAGES, addExtension, type Language } from '../add-extension';
import { deskFile } from '../desk';
import { npmShown } from '../npm';
import { report } from './report';

const MANIFEST = ['--manifest <qordia.json>', "the desk's manifest", 'qordia.json'] as const;

export function addCommands(program: Command): void {
  const add = program.command('add').description('Add to a desk.');
  add
    .command('extension')
    .argument('<name>', "the extension's name, such as pricer")
    .addOption(language('node', 'in JavaScript on Node.js, with nothing to compile'))
    .addOption(language('rust', 'in Rust, built with cargo'))
    .addOption(language('dotnet', 'in .NET, built with the dotnet SDK'))
    .option(...MANIFEST)
    .option('--no-install', "do not install the desk's packages with npm")
    .description(
      "Writes a new extension, a program the desk starts once its user signs in, into the desk's " +
        "extensions folder, and names it in the manifest's extensions. Then installs the desk's " +
        'packages, and says what is left to do.',
    )
    .action(async (name: string, options: AddExtensionOptions) => {
      const { manifest } = deskFile(options.manifest);
      const picked = NAMES.find((language) => options[language] === true) ?? 'node';
      const added = await addExtension(name, picked, manifest);
      console.log(`Added the extension ${added.id} in ${added.folder}.`);
      if (options.install) await npmShown(['install'], dirname(manifest));
      for (const note of added.notes) console.log(note);
    });
  add
    .command('theme')
    .argument('<package>', "a package's name, with a version or a tag if any")
    .option(...MANIFEST)
    .description(
      "Checks the one version of the theme npm's registry lists as theme validate checks a folder, " +
        'then installs it where npm keeps the packages of the desk, with no install script run, and ' +
        "names it in the manifest's theme.source. A theme the runtime would refuse changes nothing, " +
        'and the command exits with 1.',
    )
    .action(async (spec: string, options: { manifest: string }) => {
      const { text, added } = await addTheme(spec, options.manifest);
      report(text, added);
    });
}

type AddExtensionOptions = Partial<Record<Language, boolean>> & {
  manifest: string;
  install: boolean;
};

const NAMES = Object.keys(LANGUAGES) as Language[];

/** The flag that picks `name` as the extension's language, which the others' conflict with. */
function language(name: Language, description: string): Option {
  return new Option(`--${name}`, description).conflicts(NAMES.filter((other) => other !== name));
}
