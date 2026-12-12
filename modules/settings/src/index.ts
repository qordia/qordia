/**
 * Qordia's settings page: every setting of the desk and the key of each command, with where each
 * comes from, for the user to give their own or take it back. What machine policy locks shows as
 * locked and stays as it is.
 *
 * @packageDocumentation
 */
import { defineModule } from '@qordia/module';
import { adoptKit, failures, serially } from '@qordia/ui-kit';

import { STYLE, header, tabs } from './page';
import { SettingsList } from './settings';
import { ShortcutList } from './shortcuts';

const failed = failures('the settings page');

export default defineModule({
  async activate({ commands, deskSettings, module, theme, window }) {
    adoptKit(STYLE);
    const top = header();
    const settings = new SettingsList(deskSettings);
    // Settings tell of each change, keys of none, so the keys are read again after each change
    // and as the page shows, one reading at a time.
    const relistKeys = serially(() => shortcuts.list(), failed('list the keys'));
    const shortcuts = new ShortcutList(deskSettings, relistKeys);
    document.body.replaceChildren(
      top.element,
      ...tabs([
        ['Settings', settings.element],
        ['Shortcuts', shortcuts.element],
      ]),
    );
    await deskSettings.onChange((setting) => {
      settings.show(setting);
    });
    await theme.subscribe(top.show).catch(failed('follow the look'));
    await commands.handle(`${module.id}.show`, async () => {
      relistKeys();
      await window.show({ focus: true });
    });
    settings.list().catch(failed('list the settings'));
    relistKeys();
  },
});
