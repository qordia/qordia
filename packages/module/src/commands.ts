import type { Listener } from '@finos/fdc3-standard';
import type { CategoryInfo, CommandInfo, Connection, DockItemInfo } from '@qordia/protocol';

import { listeningEach } from './listen';

/** The commands the desk's modules contribute, which people run from a dock or a launcher. */
export interface Commands {
  /**
   * Runs `handler` each time someone runs the module's command `id`, from now on. A module
   * handles only the commands its `qordia-module.json` contributes.
   */
  handle(id: string, handler: () => void | Promise<void>): Promise<Listener>;
  /**
   * Runs any module's command `id`. It resolves once the command's module is told, and rejects
   * when that module does not handle it now.
   */
  execute(id: string): Promise<void>;
  /** Every module's commands, in the desk's order. */
  list(): Promise<CommandInfo[]>;
}

/** What a dock shows: the buttons the desk's modules contribute, and how the desk groups its apps. */
export interface Dock {
  /**
   * The categories of the apps that `windows.apps()` lists, in the order to show them: those that the
   * desk's manifest describes, with their titles and icons, then the others. An app may be in several,
   * or in none. Needs the `apps.launch` permission.
   */
  categories(): Promise<CategoryInfo[]>;
  /** The dock items, in the order to show them. Each runs its command with `commands.execute`. */
  items(): Promise<DockItemInfo[]>;
}

/** The commands over `connection`. */
export function createCommands(connection: Connection): Commands {
  const listen = listeningEach(connection, 'listen_command', 'command');
  return {
    handle(id, handler) {
      return listen(id)((event) => {
        if (event.type === 'command.run' && event.command === id) {
          Promise.resolve()
            .then(handler)
            .catch((error: unknown) => {
              console.error(`Qordia: the command ${id} failed`, error);
            });
        }
      });
    },
    execute: (id) => connection.invoke('run_command', { command: id }),
    list: () => connection.invoke('list_commands'),
  };
}

/** What a dock shows, over `connection`. */
export function createDock(connection: Connection): Dock {
  return {
    categories: () => connection.invoke('list_categories'),
    items: () => connection.invoke('list_dock_items'),
  };
}
