import type { Strings } from '@qordia/module';

/**
 * The notification center's own strings, in English. A desk's string packages may give others by
 * `qordia.notification-center.<name>`.
 */
export const english = {
  notifications: 'Notifications',
  noNotifications: 'No notifications',
  clearAll: 'Clear all',
  close: 'Close',
  /** Who sent a notification in the history, and when. */
  sent: '{app}, {time}',
};

/** The notification center's strings in the user's locale. */
export type OwnStrings = Strings<keyof typeof english>;
