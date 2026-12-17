import { spawn } from 'node:child_process';

import { InvalidArgumentError, type Command } from 'commander';

import { previewTheme } from '../preview';
import { checkTheme, newTheme } from '../theme';
import { report } from './report';

export function themeCommands(program: Command): void {
  const theme = program.command('theme').description('Check, start and show themes.');
  theme
    .command('validate')
    .argument('[folder]', 'the theme, by default this folder', '.')
    .description(
      'Checks the theme as the runtime does: it holds no code, its tokens resolve and fill ' +
        "Qordia's theme contract in each of its modes, and its text has WCAG 2.2 AA contrast. " +
        'Exits with 1 if not.',
    )
    .action(async (folder: string) => {
      const { text, passed } = await checkTheme(folder);
      report(text, passed);
    });
  theme
    .command('new')
    .argument('<folder>', 'a folder that is new or empty')
    .description(
      "Writes a theme to start from: Qordia's default theme, with the id and the name of the folder's name.",
    )
    .action(async (folder: string) => {
      console.log(`Wrote the theme ${await newTheme(folder)} in ${folder}.`);
    });
  theme
    .command('preview')
    .argument('[folder]', 'the theme, by default this folder', '.')
    .option('--port <port>', 'the port to serve on, by default a free one', port, 0)
    .option('--no-open', 'do not open the browser')
    .description(
      "Checks the theme as theme validate does, then serves on this computer a gallery of Qordia's " +
        'own modules in it, in light, dark and high contrast, and opens it in the browser. A theme ' +
        'the desk would not load is not served, and the command exits with 1. It serves until ' +
        'stopped with Ctrl+C.',
    )
    .action(async (folder: string, options: { port: number; open: boolean }) => {
      const { text, url } = await previewTheme(folder, { port: options.port });
      report(text, url !== undefined);
      if (url !== undefined && options.open) openBrowser(url);
    });
}

function port(value: string): number {
  const at = Number(value);
  if (!Number.isInteger(at) || at < 0 || at > 65535) {
    throw new InvalidArgumentError('a port is a whole number from 0 to 65535');
  }
  return at;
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
