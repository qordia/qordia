import type { ModuleContext, Strings } from '@qordia/module';

/**
 * The dock's own strings, in English. A desk's string packages may give others by
 * `qordia.dock.<name>`.
 */
export const english = {
  allApps: 'All apps',
  otherApps: 'Other',
  apps: 'Apps',
  appOpen: '{app}, open',
  appWindows: '{app}, {count} windows open',
  /** A native app whose program cannot start on this computer. */
  appUnavailable: '{app}, unavailable: {reason}',
  /** The title of a notification, which then says why. */
  notOpened: '{app} did not open',
  windowsOf: 'Windows of {app}',
  windowOfApp: '{app}, window {number}',
  newWindow: 'New window of {app}',
  /** The same of an app that is a program outside the desk, such as a native app. */
  appPrograms: '{app}, {count} programs running',
  programsOf: 'Programs of {app}',
  programOfApp: '{app}, program {number}',
  openApp: 'Open {app}',
  pin: 'Pin {app} to the dock',
  unpin: 'Unpin {app} from the dock',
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

/** What the dock's code gets, its own strings named. */
export type Context = ModuleContext<keyof typeof english>;
