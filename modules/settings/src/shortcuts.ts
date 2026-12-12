import { type DeskSettings, QordiaError, type ShortcutInfo } from '@qordia/module';
import { redraw } from '@qordia/ui-kit';

import { problemOf, row, sections } from './page';

/**
 * Every command of the desk, by module, each with the key that runs it for the user, who types
 * their own. Pressing a key would not do: the desk takes its keys from the system, and editing keys
 * such as Ctrl+A would become hotkeys.
 */
export class ShortcutList {
  readonly element = document.createElement('div');
  readonly #desk: DeskSettings;
  readonly #changed: () => void;
  readonly #hint = document.createElement('p');
  #shown: ShortcutInfo[] = [];

  /** The keys of `desk`. `changed` is called once a key is given or taken back. */
  constructor(desk: DeskSettings, changed: () => void) {
    this.#desk = desk;
    this.#changed = changed;
    this.#hint.className = 'q-settings-about';
    this.#hint.textContent = 'Type the keys for a command, such as Ctrl+Shift+K, then press Enter.';
  }

  /** Lists every command again. */
  async list(): Promise<void> {
    this.#shown = await this.#desk.shortcuts();
    const moduleOf = ({ command }: ShortcutInfo) => ({
      id: command.module,
      title: command.moduleTitle,
    });
    const drawn = sections(this.#shown, moduleOf, (shortcut) => this.#row(shortcut));
    redraw(this.element, [this.#hint, ...drawn]);
  }

  /** Why the user may not give `key` to a command, or with none take theirs back, for people. */
  #refusal(error: unknown, key: string | null): string {
    const refused = QordiaError.from(error);
    const holder = refused.code === 'conflict' ? refused.details['command'] : undefined;
    const title = this.#shown.find(({ command }) => command.id === holder)?.command.title;
    return title === undefined
      ? problemOf(error)
      : `${key ?? 'Its own key'} already runs “${title}”. Give that command another key first.`;
  }

  #row(shortcut: ShortcutInfo): HTMLElement {
    const { command, from, locked } = shortcut;
    const give = (key: string | null): void => {
      this.#desk.setShortcut(command.id, key).then(this.#changed, (error: unknown) => {
        shown.problem(this.#refusal(error, key));
      });
    };
    const input = document.createElement('input');
    input.type = 'text';
    input.value = command.hotkey ?? '';
    input.placeholder = 'None';
    input.addEventListener('change', () => {
      const typed = input.value.trim();
      if (typed !== '') {
        give(typed);
        return;
      }
      // A command keeps a key once it has one; Reset takes the user's back.
      input.value = command.hotkey ?? '';
      shown.problem('Type a key, such as Ctrl+Shift+K.');
    });
    const shown = row({
      id: command.id,
      key: `key-${command.id}`,
      title: command.title,
      control: input,
      from,
      locked,
      reset: () => {
        give(null);
      },
    });
    return shown.element;
  }
}
