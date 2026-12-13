import type { Strings } from '@qordia/module';

/**
 * The dock's own strings, in English. A desk's string packages may give others by
 * `qordia.dock.<name>`.
 */
export const english = {
  apps: 'Apps',
  openWindows: 'Open windows',
  windowOfApp: '{app}, window {number}',
  onChannel: '{window}: {channel}',
  onNoChannel: '{window}: no channel',
  changeChannel: '{window}: {channel}. Change channel',
  changeNoChannel: '{window}: no channel. Change channel',
  userChannels: 'User channels',
  noChannel: 'No channel',
  tools: 'Tools',
  session: 'Session',
  signOutOffer: 'Sign out…',
  signOut: 'Sign out',
  moveDock: 'Move the dock',
};

/** The dock's strings in the user's locale. */
export type OwnStrings = Strings<keyof typeof english>;
