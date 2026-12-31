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
  /** A native app whose program cannot start on this computer. */
  unavailableApp: 'App, unavailable: {reason}',
  workspace: 'Workspace',
  teamWorkspace: 'Team workspace',
  command: 'Command',
  results: 'Results',
  /** How many things match what the user typed. */
  found: { one: '{count} result', other: '{count} results' },
  opening: 'Opening {title}…',
  /** What Enter picks now, in the steps that save or delete a workspace. */
  enter: 'Enter: {title}',
  /** What kind of thing saving and deleting one are, among the results. */
  workspaces: 'Workspaces',
  saveWorkspace: 'Save as a workspace…',
  nameOfWorkspace: 'Name of the workspace',
  typeName: 'Type a name',
  typeOrPickName: 'Type a name, or pick the workspace to replace',
  save: 'Save “{name}”',
  replace: 'Replace “{name}”',
  /** Saves a workspace under the name of one of the team's. */
  saveOwn: 'Save your own “{name}”',
  hidesTeams: 'You then see yours in place of the team’s',
  saving: 'Saving “{name}”…',
  saved: 'Saved “{name}”',
  deleteWorkspace: 'Delete a workspace…',
  pickToDelete: 'Pick the workspace to delete',
  deleteThis: 'Delete “{name}”?',
  /** Says what `deleteThis` asks, and that Enter picks `keep`. */
  enterKeeps: 'Delete “{name}”? Enter keeps it.',
  keep: 'Keep “{name}”',
  delete: 'Delete “{name}”',
  deleted: 'Deleted “{name}”',
};

/** The launcher's strings in the user's locale. */
export type OwnStrings = Strings<keyof typeof english>;
