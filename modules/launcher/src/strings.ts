import type { Strings } from '@qordia/module';

/**
 * The launcher's own strings, in English. A desk's string packages may give others by
 * `qordia.launcher.<name>`.
 */
export const english = {
  search: 'Search',
  searchApps: 'Search apps',
  searchWorkspaces: 'Search workspaces',
  searchCommands: 'Search commands',
  searchAppsAndWorkspaces: 'Search apps and workspaces',
  searchAppsAndCommands: 'Search apps and commands',
  searchWorkspacesAndCommands: 'Search workspaces and commands',
  searchEverything: 'Search apps, workspaces and commands',
  app: 'App',
  workspace: 'Workspace',
  teamWorkspace: 'Team workspace',
  command: 'Command',
  results: 'Results',
  /** How many things match what the user typed. */
  found: { one: '{count} result', other: '{count} results' },
  opening: 'Opening {title}…',
};

/** The launcher's strings in the user's locale. */
export type OwnStrings = Strings<keyof typeof english>;
