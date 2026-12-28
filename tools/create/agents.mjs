// What `run.mjs` checks of `qordia add agent`: an agent of each template, each with a model of another
// provider, runs its tests on the desk's manifest, with no model and no runtime. And `qordia add copilot`
// installs the copilot, whose page the desk's manifest names.
import { ok } from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/** The agents it adds, by their names, with the options that `qordia add agent` gets. */
const AGENTS = {
  assistant: [],
  researcher: ['--template', 'node', '--provider', 'anthropic'],
  helper: ['--template', 'node', '--provider', 'openai'],
};

/**
 * Adds agents and the copilot to `desk`, runs the tests of those with code and builds the one with a page.
 * `exec` runs a program.
 * @param {string} desk
 * @param {(command: string, args: string[], cwd: string) => Promise<void>} exec
 */
export async function agents(desk, exec) {
  for (const [name, options] of Object.entries(AGENTS)) {
    await exec('npx', ['qordia', 'add', 'agent', name, ...options, '--no-install'], desk);
  }
  await exec('npm', ['install'], desk);
  const tests = Object.keys(AGENTS).map((name) => ['test', '-w', `apps/${name}`]);
  const builds = ['run', 'build', '-w', 'apps/assistant'];
  await Promise.all([...tests, builds].map((args) => exec('npm', args, desk)));
  console.log('   The tests of an agent of each template passed, with no model.');
  await exec('npx', ['qordia', 'add', 'copilot'], desk);
  /** @type {unknown} */
  const parsed = JSON.parse(readFileSync(join(desk, 'qordia.json'), 'utf8'));
  const { apps } = /** @type {{ apps: { appId: string, details: { url: string } }[] }} */ (parsed);
  const page = apps.find(({ appId }) => appId === 'copilot')?.details.url;
  ok(page !== undefined && existsSync(join(desk, page)), 'the desk has no page of the copilot');
  console.log('   `qordia add copilot` installed the copilot.');
}
