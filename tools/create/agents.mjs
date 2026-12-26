// What `run.mjs` checks of `qordia add agent`: an agent of each template, each with a model of another
// provider, runs its tests on the desk's manifest, with no model and no runtime.

/** The agents it adds, by their names, with the options that `qordia add agent` gets. */
const AGENTS = {
  assistant: [],
  researcher: ['--template', 'node', '--provider', 'anthropic'],
  helper: ['--template', 'node', '--provider', 'openai'],
};

/**
 * Adds agents to `desk`, runs their tests and builds the one with a page. `exec` runs a program.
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
}
