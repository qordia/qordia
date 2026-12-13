import type { Strings } from '@qordia/module';

/**
 * The settings page's own strings, in English. A desk's string packages may give others by
 * `qordia.settings.<name>`.
 */
export const english = {
  heading: 'Settings',
  settingsTab: 'Settings',
  shortcutsTab: 'Shortcuts',
  fromDefault: 'Default',
  fromDesk: 'Set by the desk',
  fromTeam: 'Set by your team',
  fromUser: 'Yours',
  locked: 'Locked by your organisation',
  reset: 'Reset',
  /** The Reset button's name for screen readers. */
  resetSetting: 'Reset {title}',
  notNumber: 'Enter a number.',
  keysHint: 'Type the keys for a command, such as Ctrl+Shift+K, then press Enter.',
  noKey: 'None',
  keyMissing: 'Type a key, such as Ctrl+Shift+K.',
  keyTaken: '{key} already runs “{command}”. Give that command another key first.',
  ownKeyTaken: 'Its own key already runs “{command}”. Give that command another key first.',
};

/** The settings page's strings in the user's locale. */
export type OwnStrings = Strings<keyof typeof english>;
