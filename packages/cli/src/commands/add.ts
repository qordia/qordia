import { dirname } from 'node:path';

import { Option, type Command } from 'commander';

import { addTheme } from '../add';
import { LANGUAGES, addExtension, type Language } from '../add-extension';
import { addApp, addModule } from '../add-web';
import type { Added } from '../adding';
import { DEFAULT_FRAMEWORK, FRAMEWORKS, type Framework } from '../create';
import { deskFile } from '../desk';
import { npmShown } from '../npm';
import { report } from './report';

const MANIFEST = ['--manifest <qordia.json>', "the desk's manifest", 'qordia.json'] as const;
const NO_INSTALL = ['--no-install', "do not install the desk's packages with npm"] as const;

export function addCommands(program: Command): void {
  const add = program.command('add').description('Add to a desk.');
  addWebCommands(add);
  add
    .command('extension')
    .argument('<name>', "the extension's name, such as pricer")
    .addOption(language('node', 'in JavaScript on Node.js, with nothing to compile'))
    .addOption(language('rust', 'in Rust, built with cargo'))
    .addOption(language('dotnet', 'in .NET, built with the dotnet SDK'))
    .option(...MANIFEST)
    .option(...NO_INSTALL)
    .description(
      "Writes a new extension, a program the desk starts once its user signs in, into the desk's " +
        "extensions folder, and names it in the manifest's extensions. Then installs the desk's " +
        'packages, and says what is left to do.',
    )
    .action(async (name: string, options: AddExtensionOptions) => {
      const { manifest } = deskFile(options.manifest);
      const picked = NAMES.find((language) => options[language] === true) ?? 'node';
      const extension = await addExtension(name, picked, manifest);
      await reportAdded(`the extension ${extension.id}`, extension, manifest, options);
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

/** `add app` and `add module`, which write a web app or module from the templates. */
function addWebCommands(add: Command): void {
  add
    .command('app')
    .argument('<name>', "the app's id and folder, such as blotter")
    .addOption(
      new Option('--template <framework>', 'its framework')
        .choices(Object.keys(FRAMEWORKS))
        .default(DEFAULT_FRAMEWORK),
    )
    .option(...MANIFEST)
    .option(...NO_INSTALL)
    .description(
      "Writes a new web app, linked to the others over FDC3, into the desk's apps folder, and " +
        "lists it in the manifest's apps. Then installs the desk's packages.",
    )
    .action(async (name: string, options: AddOptions & { template: Framework }) => {
      const { manifest } = deskFile(options.manifest);
      const app = addApp(name, options.template, manifest);
      await reportAdded(`the app ${name}`, app, manifest, options);
    });
  add
    .command('module')
    .argument('<name>', "the module's folder and the end of its id, such as channel-log")
    .option(...MANIFEST)
    .option(...NO_INSTALL)
    .description(
      "Writes a new web module, code the desk runs in a window of its own, into the desk's " +
        "modules folder, and lists it in the manifest's modules, after Qordia's own if the " +
        "manifest listed none. Then installs the desk's packages.",
    )
    .action(async (name: string, options: AddOptions) => {
      const { manifest } = deskFile(options.manifest);
      await reportAdded(`the module ${name}`, await addModule(name, manifest), manifest, options);
    });
}

interface AddOptions {
  manifest: string;
  install: boolean;
}

type AddExtensionOptions = Partial<Record<Language, boolean>> & AddOptions;

/** Says what was added, `what`, to the desk of `manifest`, installs, and says what is left. */
async function reportAdded(
  what: string,
  { folder, notes }: Added,
  manifest: string,
  options: AddOptions,
): Promise<void> {
  console.log(`Added ${what} in ${folder}.`);
  if (options.install) await npmShown(['install'], dirname(manifest));
  for (const note of notes) console.log(note);
}

const NAMES = Object.keys(LANGUAGES) as Language[];

/** The flag that picks `name` as the extension's language, which the others' conflict with. */
function language(name: Language, description: string): Option {
  return new Option(`--${name}`, description).conflicts(NAMES.filter((other) => other !== name));
}
