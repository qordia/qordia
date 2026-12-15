import type { Strings } from '@qordia/module';

/**
 * The intent resolver's own strings, in English. A desk's string packages may give others by
 * `qordia.intent-resolver.<name>`. `{intent}` is the intent's name as the app shows it.
 */
export const english = {
  openWith: 'Open with',
  from: 'From {app}',
  apps: 'Apps',
  cancel: 'Cancel',
  newWindow: '{intent} · new window',
  program: '{intent} · running program {number}',
  window: '{intent} · window {number}',
  windowInUse: '{intent} · window {number} · in use',
  windowOnChannel: '{intent} · window {number} · {channel}',
  windowOnChannelInUse: '{intent} · window {number} · {channel} · in use',
};

/** The intent resolver's strings in the user's locale. */
export type OwnStrings = Strings<keyof typeof english>;
