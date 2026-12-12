import type { Listener } from '@finos/fdc3-standard';
import type { Connection, SettingInfo, ShortcutInfo } from '@qordia/protocol';

/** A setting's value, of the type its module's manifest declares. */
export type SettingValue = SettingInfo['value'];

/**
 * Every setting of the desk and the key of each command, for the signed-in user, as a settings
 * page shows them. Needs `settings.manage`.
 */
export interface DeskSettings {
  /** Every setting: the desk's own first, then each module's, in the desk's order. */
  list(): Promise<SettingInfo[]>;
  /**
   * Gives the setting `id`, such as `qordia.dock.position`, the user's `value`, or with `null`
   * takes theirs back, so that the team's, the desk's or its default applies again. Rejects with
   * `not_found` when no module declares it, `invalid_input` when its declaration does not allow
   * the value, and `permission_denied` when machine policy locks it.
   */
  set(id: string, value: SettingValue | null): Promise<void>;
  /**
   * Calls `handler` with each setting whose value for the user changes or comes from elsewhere:
   * they set it or take theirs back, here or, unless its `scope` is `machine`, on another computer.
   * When another user signs in, list the settings again.
   */
  onChange(handler: (setting: SettingInfo) => void): Promise<Listener>;
  /** Every command of the desk, with the key that runs it for the user. */
  shortcuts(): Promise<ShortcutInfo[]>;
  /**
   * Gives `command` the user's `key`, such as `Ctrl+Shift+K`, or with `null` takes theirs back.
   * Their keys follow them to their other computers. Rejects with `conflict` when another command
   * has the key the command would have, naming it in `details.command`, `invalid_input` when `key`
   * is no key, `not_found` when there is no such command, and `permission_denied` when machine
   * policy locks its key.
   */
  setShortcut(command: string, key: string | null): Promise<void>;
}

export function createDeskSettings(connection: Connection): DeskSettings {
  return {
    list: () => connection.invoke('list_settings'),
    set: (id, value) => connection.invoke('set_any_setting', { setting: id, value }),
    onChange: (handler) =>
      connection.watch((event) => {
        if (event.type === 'desk.settingChanged') {
          handler(event.setting);
        }
      }),
    shortcuts: () => connection.invoke('list_shortcuts'),
    setShortcut: (command, key) => connection.invoke('set_shortcut', { command, key }),
  };
}
