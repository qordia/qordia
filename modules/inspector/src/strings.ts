import type { Strings } from '@qordia/module';

/**
 * The inspector's own strings, in English. A desk's string packages may give others by
 * `qordia.inspector.<name>`. In the listeners', `{types}` lists FDC3 context types, and
 * `{channel}`, `{intent}` and `{event}` are FDC3 names, as the desk has them.
 */
export const english = {
  heading: 'Desk inspector',
  asOf: 'As of {time}',
  windows: 'Windows',
  modules: 'Modules',
  channels: 'Channels',
  instances: 'FDC3 instances',
  activity: 'Activity',
  leftOut: 'Left out',
  windowTitle: 'Title',
  app: 'App',
  instance: 'Instance',
  channel: 'Channel',
  focused: 'Focused',
  module: 'Module',
  version: 'Version',
  permissions: 'Permissions',
  shows: 'Shows',
  listeners: 'Listeners',
  at: 'At',
  from: 'From',
  what: 'What',
  about: 'About',
  kind: 'Kind',
  members: 'Members',
  contexts: 'Contexts',
  noWindows: 'None open.',
  noModules: 'None loaded.',
  noInstances: 'None connected.',
  noActivity: 'Nothing yet.',
  noChannels: 'None.',
  yes: 'yes',
  no: 'no',
  desk: 'desk',
  times: '×{count}',
  bytes: '{size} B',
  kibibytes: '{size} KiB',
  noRoom: 'Left out: the snapshot has no room for it.',
  contextListener: 'context: {types}, on {channel}',
  anyContextListener: 'context: any type, on {channel}',
  userChannelListener: 'context: {types}, on its user channel',
  anyUserChannelListener: 'context: any type, on its user channel',
  intentListener: 'intent {intent}: {types}',
  anyIntentListener: 'intent {intent}: any type',
  eventListener: 'event: {event}',
  anyEventListener: 'event: any',
  privateChannelListener: 'private channel {channel}: {event}',
  anyPrivateChannelListener: 'private channel {channel}: any',
};

/** The inspector's strings in the user's locale. */
export type OwnStrings = Strings<keyof typeof english>;

/** The strings named `names`, such as a table's headings, in order. */
export function texts(strings: OwnStrings, names: readonly (keyof typeof english)[]): string[] {
  return names.map((name) => strings.text(name));
}
